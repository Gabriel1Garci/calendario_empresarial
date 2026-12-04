//! Patrón Capa de servicio: aquí viven las reglas de registrar y decidir incidencias (validaciones, bloqueo de la
//! persona, transacción y auditoría). Las rutas llaman a este módulo. Orden de bloqueo: usuario (id ascendente),
//! incidencia; el departamento no se bloquea porque nada de él cambia al registrar.
//! Al registrar se bloquea la fila de la persona `FOR UPDATE` ANTES de cualquier lectura de comprobación: así la
//! foto de la transacción se toma con el bloqueo ya concedido y ve lo que otra transacción confirmó.

use chrono::{NaiveDate, NaiveTime};
use serde_json::{json, Value};

use crate::catalogos;
use crate::departamentos::reglas::hora_a_texto;
use crate::departamentos::repo as repo_departamentos;
use crate::error::ErrorApi;
use crate::estado::EstadoApp;
use crate::fechas::{ahora_en_panama, hoy_en_panama};
use crate::feriados::repo as repo_feriados;
use crate::incidencias::bitacora::{auditar, Autor};
use crate::incidencias::modelo::{DatosIncidencia, Incidencia, NuevaIncidencia};
use crate::incidencias::presentacion::{armar_publica, armar_publicas};
use crate::incidencias::reglas::{
    calcular_tardanza, siguiente_estado, validar_periodo, Decision, EstadoIncidencia, TipoIncidencia,
};
use crate::incidencias::repo;
use crate::roles::Rol;
use crate::solicitudes::reglas::{con_primer_horario_desde_siempre, dias_de_cupo, es_dia_de_cupo, horario_en};
use crate::solicitudes::servicio::a_vigencias;
use crate::usuarios;
use crate::usuarios::modelo::Usuario;
use crate::validacion::validar_texto;

/// Máximo de caracteres del motivo "Otro" y del comentario.
const MAXIMO_TEXTO: usize = 300;

/// Error 400 con el código y el mensaje dados.
fn invalido(codigo: &'static str, mensaje: &str) -> ErrorApi {
    ErrorApi::Validacion { codigo, mensaje: mensaje.into() }
}

/// Motivo ya validado en su forma: uno del catálogo o el texto de "Otro", nunca los dos ni ninguno.
struct MotivoElegido {
    id: Option<u64>,
    otro: Option<String>,
}

/// Valida la forma del motivo y del comentario (el motivo del catálogo se comprueba después, ya con la persona bloqueada).
fn validar_motivo_y_comentario(nueva: &NuevaIncidencia) -> Result<(MotivoElegido, Option<String>), ErrorApi> {
    let otro = nueva.motivo_otro.as_deref().map(str::trim).filter(|texto| !texto.is_empty());
    if nueva.motivo_id.is_some() == otro.is_some() {
        return Err(invalido("motivo_obligatorio", "Elige un motivo del catálogo o escribe uno en \"Otro\", pero no ambos."));
    }
    let otro = otro
        .map(|texto| validar_texto(texto, MAXIMO_TEXTO, "motivo_invalido", "El motivo no puede pasar de 300 caracteres."))
        .transpose()?;
    let comentario = nueva
        .comentario
        .as_deref()
        .map(str::trim)
        .filter(|texto| !texto.is_empty())
        .map(|texto| validar_texto(texto, MAXIMO_TEXTO, "comentario_invalido", "El comentario no puede pasar de 300 caracteres."))
        .transpose()?;
    Ok((MotivoElegido { id: nueva.motivo_id, otro }, comentario))
}

/// Hora de llegada "HH:MM" de una tardanza; si falta o tiene otro formato, 400 `hora_llegada_invalida`.
fn leer_hora_de_llegada(texto: Option<&str>) -> Result<NaiveTime, ErrorApi> {
    texto
        .and_then(|texto| NaiveTime::parse_from_str(texto, "%H:%M").ok())
        .ok_or_else(|| invalido("hora_llegada_invalida", "Indica la hora de llegada con el formato HH:MM."))
}

/// Comprueba que el motivo del catálogo exista y esté activo (400 `motivo_invalido`).
async fn comprobar_motivo(conexion: &mut sqlx::MySqlConnection, motivo: &MotivoElegido) -> Result<(), ErrorApi> {
    let Some(id) = motivo.id else { return Ok(()) };
    let activo = catalogos::repo::buscar_motivo(&mut *conexion, id).await?.is_some_and(|motivo| motivo.activo);
    if activo {
        Ok(())
    } else {
        Err(invalido("motivo_invalido", "Elige un motivo válido."))
    }
}

/// Bloquea a la persona `FOR UPDATE` y, si registra RRHH por ella, a RRHH en modo compartido, en orden de id.
/// Devuelve la persona, o `None` si no existe.
pub async fn bloquear_persona_y_actor(
    conexion: &mut sqlx::MySqlConnection,
    actor_id: u64,
    persona_id: u64,
) -> Result<Option<Usuario>, ErrorApi> {
    if actor_id == persona_id {
        return usuarios::repo::buscar_por_id_para_actualizar(conexion, persona_id).await;
    }
    if actor_id < persona_id {
        usuarios::repo::bloquear_para_lectura(&mut *conexion, actor_id).await?;
        usuarios::repo::buscar_por_id_para_actualizar(conexion, persona_id).await
    } else {
        let persona = usuarios::repo::buscar_por_id_para_actualizar(&mut *conexion, persona_id).await?;
        usuarios::repo::bloquear_para_lectura(conexion, actor_id).await?;
        Ok(persona)
    }
}

/// Comprueba que ninguno de los días esté ya cubierto por una incidencia (409 `incidencia_duplicada`) ni por
/// vacaciones o un permiso de día aprobados (409 `dia_ya_cubierto`). Una ausencia (día completo) tampoco admite un
/// permiso por horas aprobado ese día; a una tardanza esos permisos solo le descuentan minutos.
async fn comprobar_dias_libres(
    conexion: &mut sqlx::MySqlConnection,
    persona_id: u64,
    dias: &[NaiveDate],
    tipo: TipoIncidencia,
) -> Result<(), ErrorApi> {
    let (Some(desde), Some(hasta)) = (dias.iter().min().copied(), dias.iter().max().copied()) else { return Ok(()) };
    let con_incidencia = repo::dias_con_incidencia_entre(&mut *conexion, persona_id, desde, hasta).await?;
    if dias.iter().any(|dia| con_incidencia.contains(dia)) {
        return Err(ErrorApi::Conflicto {
            codigo: "incidencia_duplicada",
            mensaje: "Ya hay una incidencia registrada para esa persona en esas fechas.".into(),
        });
    }
    let mut cubiertos = repo::dias_cubiertos_por_solicitudes_aprobadas(&mut *conexion, persona_id, desde, hasta).await?;
    if tipo == TipoIncidencia::Ausencia {
        cubiertos.extend(repo::dias_con_permiso_por_horas_aprobado(&mut *conexion, persona_id, desde, hasta).await?);
    }
    if dias.iter().any(|dia| cubiertos.contains(dia)) {
        return Err(ErrorApi::Conflicto {
            codigo: "dia_ya_cubierto",
            mensaje: "Esa persona tiene vacaciones o un permiso aprobado en esas fechas.".into(),
        });
    }
    Ok(())
}

/// Datos que se guardan en la auditoría de una incidencia.
fn datos_de_auditoria(datos: &DatosIncidencia, estado: EstadoIncidencia) -> Value {
    json!({
        "tipo": datos.tipo.codigo(),
        "persona_id": datos.persona_id,
        "departamento_id": datos.departamento_id,
        "fecha_inicio": datos.fecha_inicio,
        "fecha_fin": datos.fecha_fin,
        "hora_inicio": datos.hora_inicio.map(hora_a_texto),
        "hora_llegada": datos.hora_llegada.map(hora_a_texto),
        "minutos": datos.minutos,
        "motivo_id": datos.motivo_id,
        "motivo_otro": datos.motivo_otro,
        "comentario": datos.comentario,
        "estado": estado.codigo(),
    })
}

/// Registra una ausencia o una tardanza. Quien registra lo suyo la deja `registrada`; RRHH la deja ya decidida
/// (también lo propio) y, si lo hace por otra persona, la auditoría guarda a esa persona en `en_nombre_de`.
pub async fn registrar(
    estado: &EstadoApp,
    actor: &Usuario,
    ip: Option<String>,
    nueva: NuevaIncidencia,
) -> Result<Incidencia, ErrorApi> {
    let es_rrhh = actor.rol == Rol::Rrhh;
    if !es_rrhh && (nueva.persona_id.is_some() || nueva.decision.is_some()) {
        return Err(ErrorApi::ProhibidoCon {
            codigo: "solo_rrhh",
            mensaje: "Solo RRHH puede registrar por otra persona o decidir al registrar.".into(),
        });
    }
    if es_rrhh && nueva.decision.is_none() {
        return Err(invalido("decision_obligatoria", "Indica si queda justificada o injustificada."));
    }
    let decision = nueva.decision;
    let (motivo, comentario) = validar_motivo_y_comentario(&nueva)?;
    let fecha_inicio = nueva.fecha_inicio;
    let fecha_fin = nueva.fecha_fin.unwrap_or(fecha_inicio);
    let llegada = match nueva.tipo {
        TipoIncidencia::Tardanza => Some(leer_hora_de_llegada(nueva.hora_llegada.as_deref())?),
        TipoIncidencia::Ausencia if nueva.hora_llegada.is_some() => {
            return Err(invalido("hora_llegada_invalida", "La hora de llegada solo aplica a una tardanza."))
        }
        TipoIncidencia::Ausencia => None,
    };
    if nueva.tipo == TipoIncidencia::Tardanza && fecha_fin != fecha_inicio {
        return Err(invalido("rango_invalido", "Una tardanza es de un solo día."));
    }
    let persona_id = nueva.persona_id.unwrap_or(actor.id);

    let mut transaccion = estado.pool.begin().await?;
    let persona = bloquear_persona_y_actor(&mut transaccion, actor.id, persona_id)
        .await?
        .filter(|persona| persona.activo && !matches!(persona.rol, Rol::Gerencia | Rol::Admin))
        .ok_or(ErrorApi::NoEncontrado)?;
    let departamento_id = persona
        .departamento_id
        .ok_or_else(|| invalido("sin_departamento", "Primero RRHH debe asignar a la persona a un departamento."))?;
    validar_periodo(fecha_inicio, fecha_fin, hoy_en_panama(), persona.fecha_ingreso)?;
    comprobar_motivo(&mut transaccion, &motivo).await?;

    let horarios =
        con_primer_horario_desde_siempre(&a_vigencias(&repo_departamentos::horarios_del_departamento(&mut *transaccion, departamento_id).await?));
    if horarios.is_empty() {
        return Err(invalido("sin_horario", "El departamento no tiene un horario definido."));
    }
    let feriados = repo_feriados::feriados_activos_entre(&mut *transaccion, fecha_inicio, fecha_fin).await?;
    let horario = horario_en(&horarios, fecha_inicio);
    let dias = match llegada {
        None => dias_de_cupo(fecha_inicio, fecha_fin, &horarios, &feriados),
        Some(_) if horario.is_none() => {
            return Err(invalido("sin_horario", "El departamento no tenía un horario definido en esa fecha."))
        }
        Some(_) if !es_dia_de_cupo(&horarios, &feriados, fecha_inicio) => {
            return Err(invalido("dia_no_laborable", "Ese día no es laborable en el departamento o es feriado."))
        }
        Some(_) => vec![fecha_inicio],
    };
    if dias.is_empty() {
        return Err(invalido("sin_dias_laborables", "El rango elegido no tiene días laborables."));
    }
    comprobar_dias_libres(&mut transaccion, persona.id, &dias, nueva.tipo).await?;
    let tardanza = match (llegada, horario) {
        (Some(llegada), Some(horario)) => {
            let permisos = repo::permisos_por_horas_aprobados(&mut transaccion, persona.id, fecha_inicio).await?;
            Some(calcular_tardanza(fecha_inicio, horario.entrada, horario.salida, llegada, &permisos, ahora_en_panama())?)
        }
        _ => None,
    };

    let estado_final = decision.map_or(EstadoIncidencia::Registrada, Decision::estado);
    let datos = DatosIncidencia {
        persona_id: persona.id,
        departamento_id,
        tipo: nueva.tipo,
        fecha_inicio,
        fecha_fin,
        hora_inicio: tardanza.map(|tardanza| tardanza.hora_inicio),
        hora_llegada: llegada,
        minutos: tardanza.map(|tardanza| tardanza.minutos),
        motivo_id: motivo.id,
        motivo_otro: motivo.otro,
        comentario,
        estado: estado_final,
        registrada_por: actor.id,
        decidida_por: decision.map(|_| actor.id),
        dias,
    };
    let id = repo::insertar(&mut transaccion, &datos).await?;
    repo::insertar_dias(&mut transaccion, id, persona.id, &datos.dias).await?;
    let autor = Autor { actor_id: actor.id, en_nombre_de: (persona.id != actor.id).then_some(persona.id), ip };
    auditar(&mut transaccion, &autor, "incidencia_registrada", id, None, datos_de_auditoria(&datos, EstadoIncidencia::Registrada))
        .await?;
    if let Some(decision) = decision {
        let anterior = Some(json!({"estado": EstadoIncidencia::Registrada.codigo()}));
        let nuevo = json!({"estado": decision.estado().codigo(), "decidida_por": actor.id});
        auditar(&mut transaccion, &autor, "incidencia_decidida", id, anterior, nuevo).await?;
    }
    let fila = repo::buscar_por_id(&mut transaccion, id).await?.ok_or(ErrorApi::NoEncontrado)?;
    let publica = armar_publica(&mut transaccion, fila).await?;
    transaccion.commit().await?;
    Ok(publica)
}

/// RRHH decide una incidencia registrada; no puede decidir una propia ni una ya decidida.
pub async fn decidir(
    estado: &EstadoApp,
    actor: &Usuario,
    ip: Option<String>,
    id: u64,
    decision: Decision,
) -> Result<Incidencia, ErrorApi> {
    let mut transaccion = estado.pool.begin().await?;
    usuarios::repo::bloquear_para_lectura(&mut transaccion, actor.id).await?;
    let incidencia = repo::bloquear_para_decidir(&mut transaccion, id).await?.ok_or(ErrorApi::NoEncontrado)?;
    if incidencia.persona_id == actor.id {
        return Err(ErrorApi::Conflicto {
            codigo: "registro_propio",
            mensaje: "No puedes decidir una incidencia tuya; debe hacerlo otra persona de RRHH.".into(),
        });
    }
    let nuevo_estado = siguiente_estado(incidencia.estado, decision)?;
    repo::guardar_decision(&mut transaccion, id, nuevo_estado, actor.id).await?;
    let autor = Autor { actor_id: actor.id, en_nombre_de: None, ip };
    let anterior = Some(json!({"estado": incidencia.estado.codigo()}));
    let nuevo = json!({"estado": nuevo_estado.codigo(), "decidida_por": actor.id});
    auditar(&mut transaccion, &autor, "incidencia_decidida", id, anterior, nuevo).await?;
    let fila = repo::buscar_por_id(&mut transaccion, id).await?.ok_or(ErrorApi::NoEncontrado)?;
    let publica = armar_publica(&mut transaccion, fila).await?;
    transaccion.commit().await?;
    Ok(publica)
}

/// Incidencias de la persona, las más recientes primero (máximo 200).
pub async fn mias(estado: &EstadoApp, actor: &Usuario) -> Result<Vec<Incidencia>, ErrorApi> {
    let mut conexion = estado.pool.acquire().await?;
    let filas = repo::listar_de_persona(&mut conexion, actor.id).await?;
    armar_publicas(&mut conexion, filas).await
}

/// Incidencias de los departamentos que lidera el supervisor, sin las suyas (máximo 200).
pub async fn del_departamento(estado: &EstadoApp, actor: &Usuario) -> Result<Vec<Incidencia>, ErrorApi> {
    let mut conexion = estado.pool.acquire().await?;
    let filas = repo::listar_de_departamentos_del_supervisor(&mut conexion, actor.id).await?;
    armar_publicas(&mut conexion, filas).await
}

/// Incidencias registradas que espera decidir RRHH, por orden de llegada.
pub async fn pendientes(estado: &EstadoApp) -> Result<Vec<Incidencia>, ErrorApi> {
    let mut conexion = estado.pool.acquire().await?;
    let filas = repo::listar_pendientes(&mut conexion).await?;
    armar_publicas(&mut conexion, filas).await
}
