//! Patrón Capa de servicio: aquí viven las reglas de pedir, reenviar y cancelar solicitudes (validaciones,
//! transacciones con bloqueo usuario, departamento, solicitud, y auditoría). Las rutas llaman a este módulo.

use chrono::{Datelike, NaiveDate};
use rust_decimal::Decimal;
use serde_json::{json, Value};

use crate::auditoria::{self, EventoAuditoria};
use crate::catalogos;
use crate::departamentos::modelo::{Departamento, HorarioBaseFila};
use crate::departamentos::reglas::{dias_desde_texto, hora_a_texto, hora_desde_texto};
use crate::departamentos::repo as repo_departamentos;
use crate::error::ErrorApi;
use crate::estado::EstadoApp;
use crate::fechas::hoy_en_panama;
use crate::feriados::repo as repo_feriados;
use crate::roles::Rol;
use crate::solicitudes::aprobaciones::{aprobar_en_transaccion, primera_unidad_llena_del_departamento};
use crate::solicitudes::modelo::{
    DatosSolicitud, DepartamentoResumen, DiaDisponible, Disponibilidad, FranjaLlena, NuevaSolicitud, SolicitudFila,
    SolicitudPublica, TipoPermisoResumen,
};
use crate::solicitudes::reglas::{
    dias_de_cupo, es_dia_de_cupo, estado_inicial, franjas_de_permiso, horario_en, mensaje_no_disponible_al_pedir,
    puede_cancelar_aprobada, se_superpone, siguiente_estado, AccionSolicitud, EstadoSolicitud, HorarioVigencia,
    SolicitudActiva, TipoSolicitud, UnidadCupo,
};
use crate::solicitudes::repo;
use crate::usuarios;
use crate::usuarios::modelo::Usuario;
use crate::validacion::validar_texto;

/// Máximo de días que puede cubrir una solicitud o una consulta de disponibilidad.
const MAXIMO_DIAS_DE_RANGO: i64 = 366;
/// Máximo de caracteres del comentario de la persona.
const MAXIMO_COMENTARIO: usize = 300;
/// Cada franja de un permiso por horas dura media hora.
const DECIMOS_DE_HORA_POR_FRANJA: i64 = 5;

/// Convierte las filas de `horarios_base` en las vigencias que usan las reglas puras.
pub fn a_vigencias(horarios: &[HorarioBaseFila]) -> Vec<HorarioVigencia> {
    horarios
        .iter()
        .map(|horario| HorarioVigencia {
            vigente_desde: horario.vigente_desde,
            dias_laborables: dias_desde_texto(&horario.dias_laborables),
            entrada: horario.hora_entrada,
            salida: horario.hora_salida,
        })
        .collect()
}

/// Error 409 de quien aún no tiene departamento.
fn sin_departamento() -> ErrorApi {
    ErrorApi::Conflicto {
        codigo: "sin_departamento",
        mensaje: "Primero RRHH debe asignarte a un departamento.".into(),
    }
}

/// Error 400 de un rango de fechas inválido.
fn rango_invalido(mensaje: &str) -> ErrorApi {
    ErrorApi::Validacion { codigo: "rango_invalido", mensaje: mensaje.into() }
}

/// Bloquea a la persona y luego a su departamento (orden usuario, departamento) y devuelve ambos.
async fn bloquear_persona_y_departamento(
    conexion: &mut sqlx::MySqlConnection,
    actor_id: u64,
) -> Result<(Usuario, Departamento), ErrorApi> {
    let usuario = usuarios::repo::buscar_por_id_para_actualizar(&mut *conexion, actor_id)
        .await?
        .ok_or(ErrorApi::NoEncontrado)?;
    let departamento_id = usuario.departamento_id.ok_or_else(sin_departamento)?;
    let departamento = repo_departamentos::buscar_por_id_para_actualizar(&mut *conexion, departamento_id)
        .await?
        .ok_or_else(|| ErrorApi::Interno(anyhow::anyhow!("el departamento {departamento_id} del usuario no existe")))?;
    Ok((usuario, departamento))
}

/// Valida las fechas: no en el pasado, inicio <= fin, máximo 366 días y un solo día en el permiso por horas.
fn validar_fechas(tipo: TipoSolicitud, inicio: NaiveDate, fin: NaiveDate, hoy: NaiveDate) -> Result<(), ErrorApi> {
    if inicio < hoy {
        return Err(ErrorApi::Validacion {
            codigo: "fecha_pasada",
            mensaje: "La fecha de inicio no puede ser anterior a hoy.".into(),
        });
    }
    if fin < inicio || (fin - inicio).num_days() + 1 > MAXIMO_DIAS_DE_RANGO {
        return Err(rango_invalido("La fecha final no puede ser anterior a la inicial ni el rango superar 366 días."));
    }
    if tipo == TipoSolicitud::PermisoHoras && fin != inicio {
        return Err(rango_invalido("Un permiso por horas es de un solo día."));
    }
    Ok(())
}

/// Tipo de permiso activo y su goce por defecto; si falta o está inactivo, 400 `tipo_permiso_invalido`.
async fn tipo_de_permiso_activo(
    conexion: &mut sqlx::MySqlConnection,
    tipo_permiso_id: Option<u64>,
) -> Result<(u64, bool), ErrorApi> {
    let invalido = || ErrorApi::Validacion {
        codigo: "tipo_permiso_invalido",
        mensaje: "Elige un tipo de permiso válido.".into(),
    };
    let id = tipo_permiso_id.ok_or_else(invalido)?;
    let tipo = catalogos::repo::buscar_tipo(&mut *conexion, id).await?.filter(|tipo| tipo.activo).ok_or_else(invalido)?;
    Ok((tipo.id, tipo.con_goce_por_defecto))
}

/// Comentario opcional: `trim`, vacío equivale a ninguno, máximo 300 caracteres.
fn validar_comentario(comentario: Option<&str>) -> Result<Option<String>, ErrorApi> {
    match comentario.map(str::trim).filter(|texto| !texto.is_empty()) {
        None => Ok(None),
        Some(texto) => {
            validar_texto(texto, MAXIMO_COMENTARIO, "comentario_invalido", "El comentario no puede pasar de 300 caracteres.")
                .map(Some)
        }
    }
}

/// Valida lo que envía la persona y calcula las unidades de cupo que ocuparía en su departamento.
async fn preparar_datos(
    conexion: &mut sqlx::MySqlConnection,
    departamento: &Departamento,
    nueva: &NuevaSolicitud,
) -> Result<DatosSolicitud, ErrorApi> {
    let tipo = TipoSolicitud::desde_codigo(&nueva.tipo)?;
    let (tipo_permiso_id, con_goce) = if tipo == TipoSolicitud::Vacaciones {
        (None, None)
    } else {
        let (id, con_goce) = tipo_de_permiso_activo(&mut *conexion, nueva.tipo_permiso_id).await?;
        (Some(id), Some(con_goce))
    };
    let fecha_inicio = nueva.fecha_inicio;
    let fecha_fin = nueva.fecha_fin.unwrap_or(fecha_inicio);
    validar_fechas(tipo, fecha_inicio, fecha_fin, hoy_en_panama())?;
    let comentario = validar_comentario(nueva.comentario.as_deref())?;

    let horarios = a_vigencias(&repo_departamentos::horarios_del_departamento(&mut *conexion, departamento.id).await?);
    let feriados = repo_feriados::feriados_activos_entre(&mut *conexion, fecha_inicio, fecha_fin).await?;
    let (mut hora_inicio, mut hora_fin) = (None, None);
    let unidades = if tipo.es_por_dia() {
        let dias = dias_de_cupo(fecha_inicio, fecha_fin, &horarios, &feriados);
        if tipo == TipoSolicitud::PermisoDia && dias.is_empty() {
            return Err(ErrorApi::Validacion {
                codigo: "sin_dias_laborables",
                mensaje: "El rango elegido no tiene días laborables.".into(),
            });
        }
        dias.into_iter().map(|fecha| UnidadCupo { fecha, franja: None }).collect()
    } else {
        if !es_dia_de_cupo(&horarios, &feriados, fecha_inicio) {
            return Err(ErrorApi::Validacion {
                codigo: "dia_no_laborable",
                mensaje: "Ese día no es laborable en tu departamento o es feriado.".into(),
            });
        }
        let (Some(texto_inicio), Some(texto_fin)) = (nueva.hora_inicio.as_deref(), nueva.hora_fin.as_deref()) else {
            return Err(ErrorApi::Validacion {
                codigo: "horas_obligatorias",
                mensaje: "Indica la hora de inicio y la de fin del permiso.".into(),
            });
        };
        let (inicio, fin) = (hora_desde_texto(texto_inicio)?, hora_desde_texto(texto_fin)?);
        let horario = horario_en(&horarios, fecha_inicio)
            .ok_or_else(|| ErrorApi::Interno(anyhow::anyhow!("sin horario vigente en {fecha_inicio}")))?;
        let franjas = franjas_de_permiso(inicio, fin, horario)?;
        (hora_inicio, hora_fin) = (Some(inicio), Some(fin));
        franjas.into_iter().map(|franja| UnidadCupo { fecha: fecha_inicio, franja: Some(franja) }).collect()
    };
    Ok(DatosSolicitud { tipo, tipo_permiso_id, con_goce, fecha_inicio, fecha_fin, hora_inicio, hora_fin, comentario, unidades })
}

/// Comprueba que la persona no tenga otra solicitud activa que se cruce (409) y que ningún día o franja
/// pedido esté lleno en el departamento (409 `dia_no_disponible`).
async fn verificar_que_se_puede_pedir(
    conexion: &mut sqlx::MySqlConnection,
    solicitante_id: u64,
    departamento: &Departamento,
    datos: &DatosSolicitud,
    excluir: Option<u64>,
) -> Result<(), ErrorApi> {
    let nueva = SolicitudActiva {
        tipo: datos.tipo,
        fecha_inicio: datos.fecha_inicio,
        fecha_fin: datos.fecha_fin,
        franjas: datos.unidades.iter().filter_map(|unidad| unidad.franja).collect(),
    };
    let existentes =
        repo::activas_de_persona_entre(&mut *conexion, solicitante_id, datos.fecha_inicio, datos.fecha_fin, excluir).await?;
    if se_superpone(&nueva, &existentes) {
        return Err(ErrorApi::Conflicto {
            codigo: "solicitud_superpuesta",
            mensaje: "Ya tienes otra solicitud en esas fechas.".into(),
        });
    }
    if let Some(unidad) = primera_unidad_llena_del_departamento(conexion, departamento, &datos.unidades).await? {
        return Err(ErrorApi::Conflicto { codigo: "dia_no_disponible", mensaje: mensaje_no_disponible_al_pedir(unidad) });
    }
    Ok(())
}

/// Estado con el que se guarda el envío y si debe aprobarse enseguida (RRHH): la solicitud de RRHH se guarda
/// pendiente de RRHH y `aprobar_en_transaccion` la aprueba en la misma transacción.
fn estado_de_envio(usuario: &Usuario, departamento: &Departamento) -> (EstadoSolicitud, bool) {
    match estado_inicial(usuario.rol, departamento.supervisor_id.is_some()) {
        EstadoSolicitud::Aprobada => (EstadoSolicitud::PendienteRrhh, true),
        otro => (otro, false),
    }
}

/// Datos de la solicitud que se guardan en la auditoría.
fn datos_de_auditoria(fila: &SolicitudFila) -> Value {
    json!({
        "tipo": fila.tipo.codigo(),
        "tipo_permiso_id": fila.tipo_permiso_id,
        "departamento_id": fila.departamento_id,
        "fecha_inicio": fila.fecha_inicio,
        "fecha_fin": fila.fecha_fin,
        "hora_inicio": fila.hora_inicio.map(hora_a_texto),
        "hora_fin": fila.hora_fin.map(hora_a_texto),
        "comentario": fila.comentario,
        "con_goce": fila.con_goce,
        "estado": fila.estado.codigo(),
    })
}

/// Registra un evento de auditoría sobre una solicitud, hecho por `actor_id`, dentro de la transacción.
async fn auditar(
    conexion: &mut sqlx::MySqlConnection,
    actor_id: u64,
    ip: Option<String>,
    accion: &str,
    solicitud_id: u64,
    valor_anterior: Option<Value>,
    valor_nuevo: Value,
) -> Result<(), ErrorApi> {
    auditoria::registrar(
        conexion,
        EventoAuditoria {
            usuario_id: Some(actor_id),
            en_nombre_de: None,
            accion,
            entidad: "solicitud",
            entidad_id: Some(solicitud_id.to_string()),
            valor_anterior,
            valor_nuevo: Some(valor_nuevo),
            ip,
        },
    )
    .await
}

/// Arma la solicitud para el cliente: quién pide, su departamento, el tipo de permiso, los días y las horas.
async fn armar_publica(conexion: &mut sqlx::MySqlConnection, fila: SolicitudFila) -> Result<SolicitudPublica, ErrorApi> {
    let solicitante = repo::resumen_de_persona(&mut *conexion, fila.solicitante_id)
        .await?
        .ok_or_else(|| ErrorApi::Interno(anyhow::anyhow!("la solicitud {} no tiene solicitante", fila.id)))?;
    let departamento = repo_departamentos::buscar_por_id(&mut *conexion, fila.departamento_id)
        .await?
        .ok_or_else(|| ErrorApi::Interno(anyhow::anyhow!("la solicitud {} no tiene departamento", fila.id)))?;
    let tipo_permiso = match fila.tipo_permiso_id {
        Some(id) => catalogos::repo::buscar_tipo(&mut *conexion, id)
            .await?
            .map(|tipo| TipoPermisoResumen { id: tipo.id, nombre: tipo.nombre }),
        None => None,
    };
    let unidades = repo::unidades_de(&mut *conexion, fila.id).await?;
    let franjas = unidades.iter().filter(|unidad| unidad.franja.is_some()).count();
    let dias_de_cupo = u32::try_from(unidades.len() - franjas).unwrap_or(u32::MAX);
    let horas = (fila.tipo == TipoSolicitud::PermisoHoras)
        .then(|| Decimal::new(i64::try_from(franjas).unwrap_or(0) * DECIMOS_DE_HORA_POR_FRANJA, 1).normalize());
    Ok(SolicitudPublica {
        id: fila.id,
        solicitante,
        departamento: DepartamentoResumen { id: departamento.id, nombre: departamento.nombre },
        tipo: fila.tipo,
        tipo_permiso,
        fecha_inicio: fila.fecha_inicio,
        fecha_fin: fila.fecha_fin,
        hora_inicio: fila.hora_inicio.map(hora_a_texto),
        hora_fin: fila.hora_fin.map(hora_a_texto),
        comentario: fila.comentario,
        estado: fila.estado,
        con_goce: fila.con_goce,
        motivo_rechazo: fila.motivo_rechazo,
        mensaje_devolucion: fila.mensaje_devolucion,
        dias_de_cupo,
        horas,
        enviada_en: fila.enviada_en,
    })
}

/// Pide una solicitud nueva; si quien pide es RRHH queda aprobada en la misma transacción (autoaprobación).
pub async fn crear(
    estado: &EstadoApp,
    actor: &Usuario,
    ip: Option<String>,
    nueva: NuevaSolicitud,
) -> Result<SolicitudPublica, ErrorApi> {
    let mut transaccion = estado.pool.begin().await?;
    let (usuario, departamento) = bloquear_persona_y_departamento(&mut transaccion, actor.id).await?;
    let datos = preparar_datos(&mut transaccion, &departamento, &nueva).await?;
    verificar_que_se_puede_pedir(&mut transaccion, usuario.id, &departamento, &datos, None).await?;
    let (estado_nuevo, autoaprobar) = estado_de_envio(&usuario, &departamento);
    let id = repo::insertar(&mut *transaccion, usuario.id, departamento.id, &datos, estado_nuevo).await?;
    repo::guardar_unidades(&mut transaccion, id, &datos.unidades).await?;
    let fila = repo::buscar_por_id(&mut *transaccion, id).await?.ok_or(ErrorApi::NoEncontrado)?;
    auditar(&mut transaccion, usuario.id, ip.clone(), "solicitud_creada", id, None, datos_de_auditoria(&fila)).await?;
    if autoaprobar {
        aprobar_en_transaccion(&mut transaccion, usuario.id, ip, &fila, &departamento, true).await?;
    }
    let fila = repo::buscar_por_id(&mut *transaccion, id).await?.ok_or(ErrorApi::NoEncontrado)?;
    let publica = armar_publica(&mut transaccion, fila).await?;
    transaccion.commit().await?;
    Ok(publica)
}

/// Reenvía una solicitud devuelta con datos nuevos: es un envío nuevo, con el departamento actual de la persona.
pub async fn reenviar(
    estado: &EstadoApp,
    actor: &Usuario,
    ip: Option<String>,
    id: u64,
    nueva: NuevaSolicitud,
) -> Result<SolicitudPublica, ErrorApi> {
    let mut transaccion = estado.pool.begin().await?;
    let (usuario, departamento) = bloquear_persona_y_departamento(&mut transaccion, actor.id).await?;
    let anterior = repo::buscar_por_id_para_actualizar(&mut transaccion, id)
        .await?
        .filter(|fila| fila.solicitante_id == usuario.id)
        .ok_or(ErrorApi::NoEncontrado)?;
    siguiente_estado(anterior.estado, AccionSolicitud::Reenviar)?;
    let datos = preparar_datos(&mut transaccion, &departamento, &nueva).await?;
    verificar_que_se_puede_pedir(&mut transaccion, usuario.id, &departamento, &datos, Some(id)).await?;
    let (estado_nuevo, autoaprobar) = estado_de_envio(&usuario, &departamento);
    repo::reemplazar_para_reenvio(&mut *transaccion, id, departamento.id, &datos, estado_nuevo).await?;
    repo::guardar_unidades(&mut transaccion, id, &datos.unidades).await?;
    let fila = repo::buscar_por_id(&mut *transaccion, id).await?.ok_or(ErrorApi::NoEncontrado)?;
    let valor_anterior = Some(datos_de_auditoria(&anterior));
    auditar(&mut transaccion, usuario.id, ip.clone(), "solicitud_reenviada", id, valor_anterior, datos_de_auditoria(&fila))
        .await?;
    if autoaprobar {
        aprobar_en_transaccion(&mut transaccion, usuario.id, ip, &fila, &departamento, true).await?;
    }
    let fila = repo::buscar_por_id(&mut *transaccion, id).await?.ok_or(ErrorApi::NoEncontrado)?;
    let publica = armar_publica(&mut transaccion, fila).await?;
    transaccion.commit().await?;
    Ok(publica)
}

/// Cancela una solicitud: la persona que la pidió, o RRHH si está aprobada; una aprobada solo antes de su inicio.
pub async fn cancelar(
    estado: &EstadoApp,
    actor: &Usuario,
    ip: Option<String>,
    id: u64,
) -> Result<SolicitudPublica, ErrorApi> {
    let mut transaccion = estado.pool.begin().await?;
    // Orden de bloqueo: primero el departamento de la solicitud y después la solicitud misma.
    let departamento_id = repo::buscar_por_id(&mut *transaccion, id).await?.ok_or(ErrorApi::NoEncontrado)?.departamento_id;
    repo_departamentos::buscar_por_id_para_actualizar(&mut transaccion, departamento_id).await?;
    let fila = repo::buscar_por_id_para_actualizar(&mut transaccion, id).await?.ok_or(ErrorApi::NoEncontrado)?;
    let es_la_solicitante = fila.solicitante_id == actor.id;
    let es_rrhh_sobre_aprobada = actor.rol == Rol::Rrhh && fila.estado == EstadoSolicitud::Aprobada;
    if !es_la_solicitante && !es_rrhh_sobre_aprobada {
        return Err(ErrorApi::NoEncontrado);
    }
    let nuevo_estado = siguiente_estado(fila.estado, AccionSolicitud::Cancelar)?;
    if fila.estado == EstadoSolicitud::Aprobada && !puede_cancelar_aprobada(fila.fecha_inicio, hoy_en_panama()) {
        return Err(ErrorApi::Conflicto {
            codigo: "cancelacion_fuera_de_plazo",
            mensaje: "Solo puedes cancelar una solicitud aprobada antes de su fecha de inicio.".into(),
        });
    }
    repo::cambiar_estado(&mut *transaccion, id, nuevo_estado, None).await?;
    let anterior = json!({"estado": fila.estado.codigo()});
    auditar(&mut transaccion, actor.id, ip, "solicitud_cancelada", id, Some(anterior), json!({"estado": nuevo_estado.codigo()}))
        .await?;
    let fila = repo::buscar_por_id(&mut *transaccion, id).await?.ok_or(ErrorApi::NoEncontrado)?;
    let publica = armar_publica(&mut transaccion, fila).await?;
    transaccion.commit().await?;
    Ok(publica)
}

/// Solicitudes de la persona, las más recientes primero.
pub async fn mias(estado: &EstadoApp, actor: &Usuario) -> Result<Vec<SolicitudPublica>, ErrorApi> {
    let mut conexion = estado.pool.acquire().await?;
    let mut publicas = Vec::new();
    for fila in repo::listar_de_solicitante(&mut *conexion, actor.id).await? {
        publicas.push(armar_publica(&mut conexion, fila).await?);
    }
    Ok(publicas)
}

/// Disponibilidad del departamento de la persona entre `desde` y `hasta` (máximo 366 días).
pub async fn disponibilidad(
    estado: &EstadoApp,
    actor: &Usuario,
    desde: NaiveDate,
    hasta: NaiveDate,
) -> Result<Disponibilidad, ErrorApi> {
    if hasta < desde || (hasta - desde).num_days() + 1 > MAXIMO_DIAS_DE_RANGO {
        return Err(rango_invalido("El rango debe ir de una fecha inicial a una final posterior, de máximo 366 días."));
    }
    let departamento_id = actor.departamento_id.ok_or_else(sin_departamento)?;
    let mut conexion = estado.pool.acquire().await?;
    let departamento = repo_departamentos::buscar_por_id(&mut *conexion, departamento_id)
        .await?
        .ok_or_else(|| ErrorApi::Interno(anyhow::anyhow!("el departamento {departamento_id} del usuario no existe")))?;
    let horarios = a_vigencias(&repo_departamentos::horarios_del_departamento(&mut *conexion, departamento_id).await?);
    let feriados = repo_feriados::feriados_activos_entre(&mut *conexion, desde, hasta).await?;
    let por_dia = repo::ocupacion_por_dia(&mut *conexion, departamento_id, desde, hasta).await?;
    let por_franja = repo::ocupacion_por_franja(&mut *conexion, departamento_id, desde, hasta).await?;

    let dias = desde
        .iter_days()
        .take_while(|fecha| *fecha <= hasta)
        .map(|fecha| {
            let horario = horario_en(&horarios, fecha).filter(|horario| horario.dias_laborables.contains(&fecha.weekday()));
            DiaDisponible {
                fecha,
                laborable: horario.is_some(),
                feriado: feriados.contains(&fecha),
                lleno: es_dia_de_cupo(&horarios, &feriados, fecha)
                    && por_dia.get(&fecha).copied().unwrap_or(0) >= departamento.limite_por_dia,
                hora_entrada: horario.map(|horario| hora_a_texto(horario.entrada)),
                hora_salida: horario.map(|horario| hora_a_texto(horario.salida)),
            }
        })
        .collect();
    let mut llenas: Vec<_> =
        por_franja.into_iter().filter(|(_, personas)| *personas >= departamento.limite_por_hora).map(|(clave, _)| clave).collect();
    llenas.sort();
    let franjas_llenas = llenas.into_iter().map(|(fecha, franja)| FranjaLlena { fecha, inicio: hora_a_texto(franja) }).collect();
    Ok(Disponibilidad {
        departamento_id,
        limite_por_dia: departamento.limite_por_dia,
        limite_por_hora: departamento.limite_por_hora,
        dias,
        franjas_llenas,
    })
}
