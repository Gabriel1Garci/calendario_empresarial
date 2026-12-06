//! Patrón Repositorio: único lugar con el SQL de `incidencias` y `dias_incidencia`; también lee, sin importar
//! `solicitudes`, lo aprobado en `solicitudes` y `cupos_solicitud` que choca con una incidencia.

use std::collections::HashMap;

use chrono::{NaiveDate, NaiveTime};
use sqlx::QueryBuilder;

use crate::error::{es_clave_duplicada, ErrorApi};
use crate::incidencias::modelo::{DatosIncidencia, IncidenciaBloqueada, IncidenciaDelDia, IncidenciaFila};
use crate::incidencias::reglas::EstadoIncidencia;

/// Máximo de incidencias en las listas de la persona y del supervisor.
pub const MAXIMO_EN_LISTA: i64 = 200;

/// Consulta base: la incidencia con los nombres de la persona, el departamento, el motivo y quien la registró.
const SELECCION: &str = "SELECT i.id, i.persona_id, CONCAT(p.nombre, ' ', p.apellido) AS persona_nombre, \
    i.departamento_id, d.nombre AS departamento_nombre, i.tipo, i.fecha_inicio, i.fecha_fin, i.hora_llegada, i.minutos, \
    COALESCE(m.nombre, i.motivo_otro) AS motivo, i.comentario, i.estado, i.registrada_por AS registrada_por_id, \
    CONCAT(r.nombre, ' ', r.apellido) AS registrada_por_nombre, i.creado_en \
    FROM incidencias i \
    JOIN usuarios p ON p.id = i.persona_id \
    JOIN departamentos d ON d.id = i.departamento_id \
    JOIN usuarios r ON r.id = i.registrada_por \
    LEFT JOIN motivos_incidencia m ON m.id = i.motivo_id";

/// Inserta la incidencia con su estado y devuelve su id.
pub async fn insertar(conexion: &mut sqlx::MySqlConnection, datos: &DatosIncidencia) -> Result<u64, ErrorApi> {
    let resultado = sqlx::query(
        "INSERT INTO incidencias (persona_id, departamento_id, tipo, fecha_inicio, fecha_fin, hora_inicio, hora_llegada, minutos, \
         motivo_id, motivo_otro, comentario, estado, registrada_por, decidida_por, creado_en, actualizado_en) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, UTC_TIMESTAMP(3), UTC_TIMESTAMP(3))",
    )
    .bind(datos.persona_id)
    .bind(datos.departamento_id)
    .bind(datos.tipo.codigo())
    .bind(datos.fecha_inicio)
    .bind(datos.fecha_fin)
    .bind(datos.hora_inicio)
    .bind(datos.hora_llegada)
    .bind(datos.minutos)
    .bind(datos.motivo_id)
    .bind(&datos.motivo_otro)
    .bind(&datos.comentario)
    .bind(datos.estado.codigo())
    .bind(datos.registrada_por)
    .bind(datos.decidida_por)
    .execute(conexion)
    .await?;
    Ok(resultado.last_insert_id())
}

/// Inserta los días de la incidencia; si la base rechaza un día repetido de la persona, 409 `incidencia_duplicada`.
pub async fn insertar_dias(
    conexion: &mut sqlx::MySqlConnection,
    incidencia_id: u64,
    persona_id: u64,
    dias: &[NaiveDate],
) -> Result<(), ErrorApi> {
    // Solo se arma la lista de marcadores `(?, ?, ?)`; los valores siempre van con `.bind()`.
    let mut consulta = QueryBuilder::new("INSERT INTO dias_incidencia (incidencia_id, persona_id, fecha) ");
    consulta.push_values(dias, |mut fila, dia| {
        fila.push_bind(incidencia_id).push_bind(persona_id).push_bind(*dia);
    });
    match consulta.build().execute(conexion).await {
        Ok(_) => Ok(()),
        Err(error) if es_clave_duplicada(&error) => Err(ErrorApi::Conflicto {
            codigo: "incidencia_duplicada",
            mensaje: "Ya hay una incidencia registrada para esa persona en uno de esos días.".into(),
        }),
        Err(error) => Err(error.into()),
    }
}

/// Pasa la incidencia al estado decidido y guarda quién la decidió.
pub async fn guardar_decision(
    conexion: &mut sqlx::MySqlConnection,
    id: u64,
    estado: EstadoIncidencia,
    decidida_por: u64,
) -> Result<(), ErrorApi> {
    sqlx::query("UPDATE incidencias SET estado = ?, decidida_por = ?, actualizado_en = UTC_TIMESTAMP(3) WHERE id = ?")
        .bind(estado.codigo())
        .bind(decidida_por)
        .bind(id)
        .execute(conexion)
        .await?;
    Ok(())
}

/// Busca la incidencia (con los nombres unidos) por id.
pub async fn buscar_por_id(conexion: &mut sqlx::MySqlConnection, id: u64) -> Result<Option<IncidenciaFila>, ErrorApi> {
    let fila = sqlx::query_as::<_, IncidenciaFila>(&format!("{SELECCION} WHERE i.id = ?"))
        .bind(id)
        .fetch_optional(conexion)
        .await?;
    Ok(fila)
}

/// Bloquea solo la fila de `incidencias` (sin unir otras tablas, para no bloquear usuarios) y devuelve lo necesario
/// para decidirla.
pub async fn bloquear_para_decidir(
    conexion: &mut sqlx::MySqlConnection,
    id: u64,
) -> Result<Option<IncidenciaBloqueada>, ErrorApi> {
    let fila = sqlx::query_as::<_, IncidenciaBloqueada>("SELECT persona_id, estado FROM incidencias WHERE id = ? FOR UPDATE")
        .bind(id)
        .fetch_optional(conexion)
        .await?;
    Ok(fila)
}

/// Incidencias de una persona, la más reciente primero (máximo 200).
pub async fn listar_de_persona(conexion: &mut sqlx::MySqlConnection, persona_id: u64) -> Result<Vec<IncidenciaFila>, ErrorApi> {
    let filas = sqlx::query_as::<_, IncidenciaFila>(&format!(
        "{SELECCION} WHERE i.persona_id = ? ORDER BY i.fecha_inicio DESC, i.id DESC LIMIT ?"
    ))
    .bind(persona_id)
    .bind(MAXIMO_EN_LISTA)
    .fetch_all(conexion)
    .await?;
    Ok(filas)
}

/// Incidencias de los departamentos que lidera el supervisor, sin las suyas, la más reciente primero (máximo 200).
pub async fn listar_de_departamentos_del_supervisor(
    conexion: &mut sqlx::MySqlConnection,
    supervisor_id: u64,
) -> Result<Vec<IncidenciaFila>, ErrorApi> {
    let filas = sqlx::query_as::<_, IncidenciaFila>(&format!(
        "{SELECCION} WHERE i.departamento_id IN (SELECT id FROM departamentos WHERE supervisor_id = ?) \
         AND i.persona_id <> ? ORDER BY i.fecha_inicio DESC, i.id DESC LIMIT ?"
    ))
    .bind(supervisor_id)
    .bind(supervisor_id)
    .bind(MAXIMO_EN_LISTA)
    .fetch_all(conexion)
    .await?;
    Ok(filas)
}

/// Incidencias que espera decidir RRHH, por orden de llegada.
pub async fn listar_pendientes(conexion: &mut sqlx::MySqlConnection) -> Result<Vec<IncidenciaFila>, ErrorApi> {
    let filas = sqlx::query_as::<_, IncidenciaFila>(&format!("{SELECCION} WHERE i.estado = 'registrada' ORDER BY i.id"))
        .fetch_all(conexion)
        .await?;
    Ok(filas)
}

/// Días de cada incidencia, ordenados por fecha.
pub async fn dias_de(
    conexion: &mut sqlx::MySqlConnection,
    incidencias: &[u64],
) -> Result<HashMap<u64, Vec<NaiveDate>>, ErrorApi> {
    let mut por_incidencia: HashMap<u64, Vec<NaiveDate>> = HashMap::new();
    if incidencias.is_empty() {
        return Ok(por_incidencia);
    }
    // Solo se arma la lista de marcadores `(?, ?, ...)`; los valores siempre van con `.bind()`.
    let mut consulta = QueryBuilder::new("SELECT incidencia_id, fecha FROM dias_incidencia WHERE incidencia_id IN (");
    let mut separados = consulta.separated(", ");
    for id in incidencias {
        separados.push_bind(*id);
    }
    consulta.push(") ORDER BY fecha");
    let filas: Vec<(u64, NaiveDate)> = consulta.build_query_as().fetch_all(conexion).await?;
    for (id, fecha) in filas {
        por_incidencia.entry(id).or_default().push(fecha);
    }
    Ok(por_incidencia)
}

/// Días de `desde` a `hasta` en que la persona ya tiene una incidencia de cualquier tipo.
pub async fn dias_con_incidencia_entre(
    conexion: &mut sqlx::MySqlConnection,
    persona_id: u64,
    desde: NaiveDate,
    hasta: NaiveDate,
) -> Result<Vec<NaiveDate>, ErrorApi> {
    let filas: Vec<(NaiveDate,)> =
        sqlx::query_as("SELECT fecha FROM dias_incidencia WHERE persona_id = ? AND fecha BETWEEN ? AND ? ORDER BY fecha")
            .bind(persona_id)
            .bind(desde)
            .bind(hasta)
            .fetch_all(conexion)
            .await?;
    Ok(filas.into_iter().map(|(fecha,)| fecha).collect())
}

/// Ausencias y tardanzas de la persona entre `desde` y `hasta`, por fecha (lo usan las solicitudes).
pub async fn incidencias_de_persona_entre(
    conexion: &mut sqlx::MySqlConnection,
    persona_id: u64,
    desde: NaiveDate,
    hasta: NaiveDate,
) -> Result<Vec<IncidenciaDelDia>, ErrorApi> {
    let filas = sqlx::query_as::<_, IncidenciaDelDia>(
        "SELECT d.fecha, i.tipo, i.hora_inicio, i.hora_llegada FROM dias_incidencia d \
         JOIN incidencias i ON i.id = d.incidencia_id \
         WHERE d.persona_id = ? AND d.fecha BETWEEN ? AND ? ORDER BY d.fecha",
    )
    .bind(persona_id)
    .bind(desde)
    .bind(hasta)
    .fetch_all(conexion)
    .await?;
    Ok(filas)
}

/// Días de `desde` a `hasta` cubiertos por vacaciones aprobadas o por un permiso de día aprobado con cupo ese día.
pub async fn dias_cubiertos_por_solicitudes_aprobadas(
    conexion: &mut sqlx::MySqlConnection,
    persona_id: u64,
    desde: NaiveDate,
    hasta: NaiveDate,
) -> Result<Vec<NaiveDate>, ErrorApi> {
    let vacaciones: Vec<(NaiveDate, NaiveDate)> = sqlx::query_as(
        "SELECT fecha_inicio, fecha_fin FROM solicitudes WHERE solicitante_id = ? AND estado = 'aprobada' \
         AND tipo = 'vacaciones' AND fecha_inicio <= ? AND fecha_fin >= ?",
    )
    .bind(persona_id)
    .bind(hasta)
    .bind(desde)
    .fetch_all(&mut *conexion)
    .await?;
    let permisos: Vec<(NaiveDate,)> = sqlx::query_as(
        "SELECT c.fecha FROM cupos_solicitud c JOIN solicitudes s ON s.id = c.solicitud_id \
         WHERE s.solicitante_id = ? AND s.estado = 'aprobada' AND s.tipo = 'permiso_dia' AND c.franja_inicio IS NULL \
         AND c.fecha BETWEEN ? AND ?",
    )
    .bind(persona_id)
    .bind(desde)
    .bind(hasta)
    .fetch_all(&mut *conexion)
    .await?;
    let mut dias: Vec<NaiveDate> = desde
        .iter_days()
        .take_while(|dia| *dia <= hasta)
        .filter(|dia| vacaciones.iter().any(|(inicio, fin)| inicio <= dia && dia <= fin))
        .collect();
    dias.extend(permisos.into_iter().map(|(fecha,)| fecha));
    dias.sort_unstable();
    dias.dedup();
    Ok(dias)
}

/// Días de `desde` a `hasta` en que la persona tiene algún permiso por horas aprobado.
pub async fn dias_con_permiso_por_horas_aprobado(
    conexion: &mut sqlx::MySqlConnection,
    persona_id: u64,
    desde: NaiveDate,
    hasta: NaiveDate,
) -> Result<Vec<NaiveDate>, ErrorApi> {
    let filas: Vec<(NaiveDate,)> = sqlx::query_as(
        "SELECT DISTINCT c.fecha FROM cupos_solicitud c JOIN solicitudes s ON s.id = c.solicitud_id          WHERE s.solicitante_id = ? AND s.estado = 'aprobada' AND s.tipo = 'permiso_horas'          AND c.fecha BETWEEN ? AND ?",
    )
    .bind(persona_id)
    .bind(desde)
    .bind(hasta)
    .fetch_all(conexion)
    .await?;
    Ok(filas.into_iter().map(|(fecha,)| fecha).collect())
}

/// Permisos por horas aprobados de la persona en `fecha` (uno de varios días cuenta en cada día que ocupa), como (inicio, fin).
pub async fn permisos_por_horas_aprobados(
    conexion: &mut sqlx::MySqlConnection,
    persona_id: u64,
    fecha: NaiveDate,
) -> Result<Vec<(NaiveTime, NaiveTime)>, ErrorApi> {
    let filas: Vec<(u64, NaiveTime, NaiveTime)> = sqlx::query_as(
        "SELECT DISTINCT s.id, s.hora_inicio, s.hora_fin FROM solicitudes s JOIN cupos_solicitud c ON c.solicitud_id = s.id          WHERE s.solicitante_id = ? AND s.estado = 'aprobada' AND s.tipo = 'permiso_horas' AND c.fecha = ?          AND s.hora_inicio IS NOT NULL AND s.hora_fin IS NOT NULL",
    )
    .bind(persona_id)
    .bind(fecha)
    .fetch_all(conexion)
    .await?;
    Ok(filas.into_iter().map(|(_, inicio, fin)| (inicio, fin)).collect())
}
