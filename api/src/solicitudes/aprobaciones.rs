//! Patrón Servicio de dominio (verificación de cupos y aprobación en dos niveles): decide si una solicitud cabe
//! en el departamento, la aprueba o rechaza y devuelve a las pendientes que compiten por el último cupo.
//! Lo usan la autoaprobación de RRHH al pedir y las bandejas del supervisor y de RRHH.

use std::collections::HashMap;

use serde_json::json;
use sqlx::MySqlPool;

use crate::departamentos::modelo::Departamento;
use crate::departamentos::repo as repo_departamentos;
use crate::error::ErrorApi;
use crate::estado::EstadoApp;
use crate::incidencias;
use crate::incidencias::reglas::{permiso_cruza_tardanza, TipoIncidencia};
use crate::roles::Rol;
use crate::saldo::modelo::DatosDeSaldo;
use crate::saldo::reglas::{aviso_de_saldo, dias_calendario, AvisoSaldo};
use crate::saldo::repo as repo_saldo;
use crate::saldo::servicio::saldo_calculado;
use crate::solicitudes::bitacora::auditar;
use crate::solicitudes::modelo::{
    Aprobacion, CambioDeEstado, Rechazo, SolicitudEnBandeja, SolicitudFila, SolicitudParaSupervisor, SolicitudPublica,
};
use crate::solicitudes::reglas::{
    aviso_total, mensaje_cupo_lleno_al_aprobar, mensaje_devolucion, siguiente_estado, AccionSolicitud, EstadoSolicitud,
    TipoSolicitud, UnidadCupo,
};
use crate::solicitudes::presentacion::armar_publica;
use crate::solicitudes::repo;
use crate::usuarios;
use crate::usuarios::modelo::Usuario;
use crate::validacion::validar_texto;

/// Máximo de caracteres del motivo de rechazo.
const MAXIMO_MOTIVO: usize = 300;

/// Si la solicitud la decide RRHH en vez del supervisor: el departamento no tiene supervisor, o el supervisor es la
/// propia solicitante (no puede decidir sobre la suya y la solicitud quedaría sin quien la resuelva).
fn departamento_sin_supervisor(departamento: &Departamento, solicitud: &SolicitudFila) -> bool {
    departamento.supervisor_id.is_none() || departamento.supervisor_id == Some(solicitud.solicitante_id)
}

/// Departamento de la solicitud, leído por el pool ANTES de abrir la transacción: así no se pide una segunda
/// conexión con otra ya retenida (agotaría el pool) y la transacción no fija su lectura consistente antes de
/// bloquear el departamento.
pub async fn departamento_de_la_solicitud(pool: &MySqlPool, id: u64) -> Result<u64, ErrorApi> {
    Ok(repo::buscar_por_id(pool, id).await?.ok_or(ErrorApi::NoEncontrado)?.departamento_id)
}

/// Dentro de la transacción: bloquea el departamento leído antes y relee la solicitud `FOR UPDATE` (orden de
/// bloqueo departamento, solicitud). Si la solicitud cambió de departamento mientras tanto, 409 `transicion_invalida`.
pub async fn bloquear_solicitud_con_su_departamento(
    conexion: &mut sqlx::MySqlConnection,
    id: u64,
    departamento_id: u64,
) -> Result<(SolicitudFila, Departamento), ErrorApi> {
    let departamento = repo_departamentos::buscar_por_id_para_actualizar(&mut *conexion, departamento_id)
        .await?
        .ok_or_else(|| ErrorApi::Interno(anyhow::anyhow!("el departamento {departamento_id} de la solicitud no existe")))?;
    let solicitud = repo::buscar_por_id_para_actualizar(&mut *conexion, id).await?.ok_or(ErrorApi::NoEncontrado)?;
    if solicitud.departamento_id != departamento_id {
        return Err(ErrorApi::Conflicto {
            codigo: "transicion_invalida",
            mensaje: "La solicitud cambió mientras se procesaba. Vuelve a intentarlo.".into(),
        });
    }
    Ok((solicitud, departamento))
}

/// Unidades (en orden de fecha y franja) que ya alcanzaron el límite del departamento: los días completos
/// contra `limite_por_dia` y las franjas contra `limite_por_hora` (dos contadores independientes).
/// Solo cuentan las solicitudes ya aprobadas, así que una solicitud pendiente nunca se cuenta a sí misma.
pub async fn unidades_llenas_del_departamento(
    conexion: &mut sqlx::MySqlConnection,
    departamento: &Departamento,
    unidades: &[UnidadCupo],
) -> Result<Vec<UnidadCupo>, ErrorApi> {
    let (Some(desde), Some(hasta)) = (
        unidades.iter().map(|unidad| unidad.fecha).min(),
        unidades.iter().map(|unidad| unidad.fecha).max(),
    ) else {
        return Ok(Vec::new());
    };
    let mut llenas = Vec::new();
    if unidades.iter().any(|unidad| unidad.franja.is_none()) {
        let ocupacion = repo::ocupacion_por_dia(&mut *conexion, departamento.id, desde, hasta).await?;
        llenas.extend(unidades.iter().filter(|unidad| {
            unidad.franja.is_none() && ocupacion.get(&unidad.fecha).copied().unwrap_or(0) >= departamento.limite_por_dia
        }));
    }
    if unidades.iter().any(|unidad| unidad.franja.is_some()) {
        let ocupacion = repo::ocupacion_por_franja(&mut *conexion, departamento.id, desde, hasta).await?;
        llenas.extend(unidades.iter().filter(|unidad| {
            unidad.franja.is_some_and(|franja| {
                ocupacion.get(&(unidad.fecha, franja)).copied().unwrap_or(0) >= departamento.limite_por_hora
            })
        }));
    }
    let mut llenas: Vec<UnidadCupo> = llenas.into_iter().copied().collect();
    llenas.sort_by_key(|unidad| (unidad.fecha, unidad.franja));
    Ok(llenas)
}

/// Primera unidad (en orden de fecha y franja) que ya alcanzó el límite del departamento.
pub async fn primera_unidad_llena_del_departamento(
    conexion: &mut sqlx::MySqlConnection,
    departamento: &Departamento,
    unidades: &[UnidadCupo],
) -> Result<Option<UnidadCupo>, ErrorApi> {
    Ok(unidades_llenas_del_departamento(conexion, departamento, unidades).await?.first().copied())
}

/// Comprueba que la persona no tenga una ausencia o tardanza que se cruce con la solicitud (409 `ausencia_registrada`),
/// para no descontar dos veces: vacaciones, cualquier incidencia de todo el rango; permiso de día, de sus días de cupo;
/// permiso por horas, de sus días de cupo, una ausencia ese día o una tardanza cuyo tramo `[hora_inicio, llegada)` se cruce con sus horas.
/// El llamador ya bloqueó la fila de la persona (así la incidencia y la aprobación no pueden cruzarse).
pub async fn verificar_sin_incidencias(
    conexion: &mut sqlx::MySqlConnection,
    persona_id: u64,
    tipo: TipoSolicitud,
    fechas: (chrono::NaiveDate, chrono::NaiveDate),
    unidades: &[UnidadCupo],
    horas: Option<(chrono::NaiveTime, chrono::NaiveTime)>,
) -> Result<(), ErrorApi> {
    let dias: Vec<chrono::NaiveDate> = match tipo {
        TipoSolicitud::Vacaciones => fechas.0.iter_days().take_while(|dia| *dia <= fechas.1).collect(),
        TipoSolicitud::PermisoDia | TipoSolicitud::PermisoHoras => {
            let mut dias: Vec<_> = unidades.iter().map(|unidad| unidad.fecha).collect();
            dias.dedup();
            dias
        }
    };
    let (Some(desde), Some(hasta)) = (dias.iter().min().copied(), dias.iter().max().copied()) else { return Ok(()) };
    let existentes = incidencias::repo::incidencias_de_persona_entre(conexion, persona_id, desde, hasta).await?;
    let choca = existentes.iter().filter(|incidencia| dias.contains(&incidencia.fecha)).any(|incidencia| {
        match (tipo, incidencia.tipo, incidencia.hora_inicio, incidencia.hora_llegada, horas) {
            (TipoSolicitud::PermisoHoras, TipoIncidencia::Tardanza, Some(inicio), Some(llegada), Some((desde, hasta))) => {
                permiso_cruza_tardanza(inicio, llegada, desde, hasta)
            }
            (TipoSolicitud::PermisoHoras, TipoIncidencia::Tardanza, ..) => false,
            _ => true,
        }
    });
    if choca {
        return Err(ErrorApi::Conflicto {
            codigo: "ausencia_registrada",
            mensaje: "Hay una ausencia o tardanza registrada que se cruza con esas fechas u horas; no se puede pedir ni aprobar."
                .into(),
        });
    }
    Ok(())
}

/// Aprueba la solicitud dentro de la transacción del llamador: verifica el cupo de sus unidades (409 `cupo_lleno`),
/// la pasa a `aprobada` (con `con_goce` si RRHH lo cambia), registra quién la aprobó, audita `solicitud_aprobada` y
/// devuelve a las pendientes que competían por una unidad que con esta aprobación llegó al límite.
/// El llamador ya bloqueó a la persona, el departamento y la solicitud (orden usuario, departamento, solicitudes).
pub async fn aprobar_en_transaccion(
    conexion: &mut sqlx::MySqlConnection,
    actor_id: u64,
    ip: Option<String>,
    solicitud: &SolicitudFila,
    departamento: &Departamento,
    con_goce: Option<bool>,
    autoaprobada: bool,
) -> Result<(), ErrorApi> {
    let unidades = repo::unidades_de(&mut *conexion, solicitud.id).await?;
    let horas = solicitud.hora_inicio.zip(solicitud.hora_fin);
    verificar_sin_incidencias(
        &mut *conexion,
        solicitud.solicitante_id,
        solicitud.tipo,
        (solicitud.fecha_inicio, solicitud.fecha_fin),
        &unidades,
        horas,
    )
    .await?;
    if let Some(unidad) = primera_unidad_llena_del_departamento(conexion, departamento, &unidades).await? {
        return Err(ErrorApi::Conflicto { codigo: "cupo_lleno", mensaje: mensaje_cupo_lleno_al_aprobar(unidad) });
    }
    let cambio =
        CambioDeEstado { decidida_rrhh_por: Some(actor_id), con_goce, ..CambioDeEstado::a(EstadoSolicitud::Aprobada) };
    repo::cambiar_estado(&mut *conexion, solicitud.id, &cambio).await?;
    let anterior = Some(json!({"estado": solicitud.estado.codigo(), "con_goce": solicitud.con_goce}));
    let nuevo = json!({
        "estado": EstadoSolicitud::Aprobada.codigo(),
        "con_goce": con_goce.or(solicitud.con_goce),
        "autoaprobada": autoaprobada,
    });
    auditar(&mut *conexion, actor_id, ip.clone(), "solicitud_aprobada", solicitud.id, anterior, nuevo).await?;
    devolver_a_las_que_compiten(conexion, actor_id, ip, solicitud, departamento, &unidades).await
}

/// Pasa una solicitud pendiente a `devuelta` con ese mensaje y audita `solicitud_devuelta`; si ya no está pendiente
/// (p. ej. la devolvió una unidad anterior) no la toca. La solicitud ya está bloqueada por el llamador.
async fn devolver_una(
    conexion: &mut sqlx::MySqlConnection,
    actor_id: u64,
    ip: Option<String>,
    pendiente: &SolicitudFila,
    mensaje: &str,
) -> Result<(), ErrorApi> {
    let Ok(estado_nuevo) = siguiente_estado(pendiente.estado, AccionSolicitud::Devolver) else { return Ok(()) };
    let cambio = CambioDeEstado { mensaje_devolucion: Some(mensaje.to_string()), ..CambioDeEstado::a(estado_nuevo) };
    repo::cambiar_estado(&mut *conexion, pendiente.id, &cambio).await?;
    let anterior = Some(json!({"estado": pendiente.estado.codigo()}));
    let nuevo = json!({"estado": estado_nuevo.codigo(), "mensaje_devolucion": mensaje});
    auditar(&mut *conexion, actor_id, ip, "solicitud_devuelta", pendiente.id, anterior, nuevo).await
}

/// Devuelve todas las solicitudes pendientes de una persona con ese mensaje (p. ej. al cambiarla de departamento)
/// y devuelve los ids. Las aprobadas no se tocan. El llamador ya bloqueó a la persona y su departamento anterior.
pub async fn devolver_pendientes_de(
    conexion: &mut sqlx::MySqlConnection,
    actor_id: u64,
    ip: Option<String>,
    solicitante_id: u64,
    mensaje: &str,
) -> Result<Vec<u64>, ErrorApi> {
    let mut devueltas = Vec::new();
    for pendiente in repo::pendientes_de_persona_para_actualizar(&mut *conexion, solicitante_id).await? {
        devolver_una(&mut *conexion, actor_id, ip.clone(), &pendiente, mensaje).await?;
        devueltas.push(pendiente.id);
    }
    Ok(devueltas)
}

/// Para cada unidad que con esta aprobación llegó al límite, devuelve (con su mensaje) a las solicitudes
/// pendientes del departamento que la contienen; cada una recibe el mensaje de la primera unidad llena que tiene.
async fn devolver_a_las_que_compiten(
    conexion: &mut sqlx::MySqlConnection,
    actor_id: u64,
    ip: Option<String>,
    aprobada: &SolicitudFila,
    departamento: &Departamento,
    unidades: &[UnidadCupo],
) -> Result<(), ErrorApi> {
    for unidad in unidades_llenas_del_departamento(&mut *conexion, departamento, unidades).await? {
        for id in repo::pendientes_con_unidad(&mut *conexion, departamento.id, unidad, aprobada.id).await? {
            let pendiente = repo::buscar_por_id_para_actualizar(&mut *conexion, id).await?.ok_or(ErrorApi::NoEncontrado)?;
            devolver_una(conexion, actor_id, ip.clone(), &pendiente, &mensaje_devolucion(unidad)).await?;
        }
    }
    Ok(())
}

/// El supervisor solo decide sobre solicitudes de su departamento y nunca sobre la suya.
fn supervisor_puede_decidir(actor: &Usuario, solicitud: &SolicitudFila, departamento: &Departamento) -> bool {
    departamento.supervisor_id == Some(actor.id) && solicitud.solicitante_id != actor.id
}

/// Goce que se guarda al aprobar: solo cuenta en permisos; en vacaciones o si no llega, no cambia.
fn goce_al_aprobar(solicitud: &SolicitudFila, aprobacion: &Aprobacion) -> Option<bool> {
    if solicitud.tipo == TipoSolicitud::Vacaciones {
        None
    } else {
        aprobacion.con_goce
    }
}

/// Entrega la solicitud ya actualizada, tal como la ve el cliente.
async fn publica_actualizada(conexion: &mut sqlx::MySqlConnection, id: u64) -> Result<SolicitudPublica, ErrorApi> {
    let fila = repo::buscar_por_id(&mut *conexion, id).await?.ok_or(ErrorApi::NoEncontrado)?;
    armar_publica(conexion, fila).await
}

/// Saldos de todas las personas con vacaciones en la bandeja, pedidos UNA sola vez (sin una consulta por solicitud).
async fn saldos_de_la_bandeja(
    conexion: &mut sqlx::MySqlConnection,
    filas: &[SolicitudFila],
) -> Result<HashMap<u64, DatosDeSaldo>, ErrorApi> {
    let mut ids: Vec<u64> =
        filas.iter().filter(|fila| fila.tipo == TipoSolicitud::Vacaciones).map(|fila| fila.solicitante_id).collect();
    ids.sort_unstable();
    ids.dedup();
    repo_saldo::saldos_de(conexion, &ids).await
}

/// Aviso de saldo de una solicitud: solo las vacaciones lo tienen (días calendario contra los disponibles de hoy).
fn aviso_de_la_solicitud(fila: &SolicitudFila, saldos: &HashMap<u64, DatosDeSaldo>) -> Option<AvisoSaldo> {
    if fila.tipo != TipoSolicitud::Vacaciones {
        return None;
    }
    let datos = saldos.get(&fila.solicitante_id)?;
    Some(aviso_de_saldo(saldo_calculado(datos).disponibles, dias_calendario(fila.fecha_inicio, fila.fecha_fin)))
}

/// Bandeja del supervisor: sus `pendiente_supervisor` por orden de envío (vacía si no lidera ningún departamento).
pub async fn bandeja_supervisor(estado: &EstadoApp, actor: &Usuario) -> Result<Vec<SolicitudParaSupervisor>, ErrorApi> {
    let mut conexion = estado.pool.acquire().await?;
    let filas = repo::pendientes_del_supervisor(&mut *conexion, actor.id).await?;
    let saldos = saldos_de_la_bandeja(&mut conexion, &filas).await?;
    let mut bandeja = Vec::new();
    for fila in filas {
        let aviso_saldo = aviso_de_la_solicitud(&fila, &saldos);
        bandeja.push(SolicitudParaSupervisor { solicitud: armar_publica(&mut conexion, fila).await?, aviso_saldo });
    }
    Ok(bandeja)
}

/// Bandeja de RRHH: orden de llegada y aviso de cuántas personas faltarían si se aprueba cada solicitud.
pub async fn bandeja_rrhh(estado: &EstadoApp) -> Result<Vec<SolicitudEnBandeja>, ErrorApi> {
    let mut conexion = estado.pool.acquire().await?;
    let filas = repo::pendientes_de_rrhh(&mut *conexion).await?;
    let saldos = saldos_de_la_bandeja(&mut conexion, &filas).await?;
    let mut bandeja = Vec::new();
    for (posicion, fila) in filas.into_iter().enumerate() {
        let unidades = repo::unidades_de(&mut *conexion, fila.id).await?;
        let por_dia = repo::ocupacion_por_dia(&mut *conexion, fila.departamento_id, fila.fecha_inicio, fila.fecha_fin).await?;
        let por_franja =
            repo::ocupacion_por_franja(&mut *conexion, fila.departamento_id, fila.fecha_inicio, fila.fecha_fin).await?;
        let aviso = aviso_total(&unidades, &por_dia, &por_franja);
        let aviso_saldo = aviso_de_la_solicitud(&fila, &saldos);
        bandeja.push(SolicitudEnBandeja {
            solicitud: armar_publica(&mut conexion, fila).await?,
            orden_de_llegada: u32::try_from(posicion + 1).unwrap_or(u32::MAX),
            aviso_total: aviso,
            aviso_saldo,
        });
    }
    Ok(bandeja)
}

/// El supervisor aprueba su nivel: la solicitud pasa a `pendiente_rrhh`.
pub async fn aprobar_supervisor(
    estado: &EstadoApp,
    actor: &Usuario,
    ip: Option<String>,
    id: u64,
    aprobacion: Aprobacion,
) -> Result<SolicitudPublica, ErrorApi> {
    let departamento_leido = departamento_de_la_solicitud(&estado.pool, id).await?;
    let mut transaccion = estado.pool.begin().await?;
    usuarios::repo::bloquear_para_lectura(&mut transaccion, actor.id).await?;
    let (solicitud, departamento) =
        bloquear_solicitud_con_su_departamento(&mut transaccion, id, departamento_leido).await?;
    if !supervisor_puede_decidir(actor, &solicitud, &departamento) {
        return Err(ErrorApi::NoEncontrado);
    }
    let nuevo_estado = siguiente_estado(solicitud.estado, AccionSolicitud::AprobarSupervisor)?;
    let cambio = CambioDeEstado {
        decidida_supervisor_por: Some(actor.id),
        con_goce: goce_al_aprobar(&solicitud, &aprobacion),
        ..CambioDeEstado::a(nuevo_estado)
    };
    repo::cambiar_estado(&mut *transaccion, id, &cambio).await?;
    let anterior = Some(json!({"estado": solicitud.estado.codigo()}));
    let nuevo = json!({"estado": nuevo_estado.codigo(), "con_goce": cambio.con_goce.or(solicitud.con_goce)});
    auditar(&mut transaccion, actor.id, ip, "solicitud_aprobada_supervisor", id, anterior, nuevo).await?;
    let publica = publica_actualizada(&mut transaccion, id).await?;
    transaccion.commit().await?;
    Ok(publica)
}

/// RRHH da la aprobación final (también de las huérfanas sin supervisor); verifica cupo y devuelve a las que compiten.
pub async fn aprobar_rrhh(
    estado: &EstadoApp,
    actor: &Usuario,
    ip: Option<String>,
    id: u64,
    aprobacion: Aprobacion,
) -> Result<SolicitudPublica, ErrorApi> {
    let leida = repo::buscar_por_id(&estado.pool, id).await?.ok_or(ErrorApi::NoEncontrado)?;
    let mut transaccion = estado.pool.begin().await?;
    // Quien aprueba y la persona de la solicitud, en modo compartido y por id: así una ausencia que se registra a la
    // vez (que bloquea a la persona `FOR UPDATE`) y esta aprobación no pueden cruzarse.
    let mut a_bloquear = vec![actor.id, leida.solicitante_id];
    a_bloquear.sort_unstable();
    a_bloquear.dedup();
    for usuario_id in a_bloquear {
        usuarios::repo::bloquear_para_lectura(&mut transaccion, usuario_id).await?;
    }
    let (solicitud, departamento) =
        bloquear_solicitud_con_su_departamento(&mut transaccion, id, leida.departamento_id).await?;
    let accion = AccionSolicitud::AprobarRrhh {
        departamento_sin_supervisor: departamento_sin_supervisor(&departamento, &solicitud),
    };
    siguiente_estado(solicitud.estado, accion)?;
    let con_goce = goce_al_aprobar(&solicitud, &aprobacion);
    aprobar_en_transaccion(&mut transaccion, actor.id, ip, &solicitud, &departamento, con_goce, false).await?;
    let publica = publica_actualizada(&mut transaccion, id).await?;
    transaccion.commit().await?;
    Ok(publica)
}

/// Rechaza con motivo obligatorio: el supervisor de ese departamento (en `pendiente_supervisor`) o RRHH.
pub async fn rechazar(
    estado: &EstadoApp,
    actor: &Usuario,
    ip: Option<String>,
    id: u64,
    rechazo: Rechazo,
) -> Result<SolicitudPublica, ErrorApi> {
    let motivo = validar_texto(
        &rechazo.motivo,
        MAXIMO_MOTIVO,
        "motivo_obligatorio",
        "Escribe el motivo del rechazo (máximo 300 caracteres).",
    )?;
    let departamento_leido = departamento_de_la_solicitud(&estado.pool, id).await?;
    let mut transaccion = estado.pool.begin().await?;
    usuarios::repo::bloquear_para_lectura(&mut transaccion, actor.id).await?;
    let (solicitud, departamento) =
        bloquear_solicitud_con_su_departamento(&mut transaccion, id, departamento_leido).await?;
    let por_rrhh = actor.rol == Rol::Rrhh;
    if !por_rrhh && !supervisor_puede_decidir(actor, &solicitud, &departamento) {
        return Err(ErrorApi::NoEncontrado);
    }
    let accion = AccionSolicitud::Rechazar {
        por_rrhh,
        departamento_sin_supervisor: departamento_sin_supervisor(&departamento, &solicitud),
    };
    let nuevo_estado = siguiente_estado(solicitud.estado, accion)?;
    let cambio = CambioDeEstado {
        decidida_supervisor_por: (!por_rrhh).then_some(actor.id),
        decidida_rrhh_por: por_rrhh.then_some(actor.id),
        motivo_rechazo: Some(motivo.clone()),
        ..CambioDeEstado::a(nuevo_estado)
    };
    repo::cambiar_estado(&mut *transaccion, id, &cambio).await?;
    let anterior = Some(json!({"estado": solicitud.estado.codigo()}));
    let nuevo = json!({"estado": nuevo_estado.codigo(), "motivo": motivo});
    auditar(&mut transaccion, actor.id, ip, "solicitud_rechazada", id, anterior, nuevo).await?;
    let publica = publica_actualizada(&mut transaccion, id).await?;
    transaccion.commit().await?;
    Ok(publica)
}
