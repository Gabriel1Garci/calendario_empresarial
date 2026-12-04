//! Patrón Repositorio: único lugar con el SQL del calendario (solo lectura); el resto del código pide datos por función.
//! Lee también las tablas de incidencias y horas extra, sin pasar por esos módulos.

use std::collections::HashMap;

use chrono::NaiveDate;
use sqlx::{MySql, QueryBuilder};

use crate::calendario::modelo::{HorasExtraConfirmadas, IncidenciaDecidida, SolicitudAprobada};
use crate::calendario::reglas::Alcance;
use crate::error::ErrorApi;

/// Agrega al filtro el alcance: el departamento guardado en el registro o, siempre, lo propio de `actor_id`.
fn limitar_al_alcance(
    consulta: &mut QueryBuilder<'_, MySql>,
    alcance: &Alcance,
    actor_id: u64,
    columna_departamento: &str,
    columna_persona: &str,
) {
    if let Alcance::Departamento(departamento_id) = alcance {
        consulta.push(format!(" AND ({columna_departamento} = ")).push_bind(*departamento_id);
        consulta.push(format!(" OR {columna_persona} = ")).push_bind(actor_id).push(")");
    }
}

/// Solicitudes aprobadas que tocan la ventana, de personas activas que no son Admin, del alcance o propias de `actor_id`.
pub async fn aprobadas_entre(
    conexion: &mut sqlx::MySqlConnection,
    alcance: &Alcance,
    actor_id: u64,
    desde: NaiveDate,
    hasta: NaiveDate,
) -> Result<Vec<SolicitudAprobada>, ErrorApi> {
    let mut consulta = QueryBuilder::new(
        "SELECT s.id, s.solicitante_id, CONCAT(u.nombre, ' ', u.apellido) AS solicitante_nombre, \
         s.departamento_id, d.nombre AS departamento_nombre, d.supervisor_id, s.tipo, s.fecha_inicio, s.fecha_fin, \
         s.hora_inicio, s.hora_fin, s.tipo_permiso_id, t.nombre AS tipo_permiso_nombre \
         FROM solicitudes s \
         JOIN usuarios u ON u.id = s.solicitante_id \
         JOIN departamentos d ON d.id = s.departamento_id \
         LEFT JOIN tipos_permiso t ON t.id = s.tipo_permiso_id \
         WHERE s.estado = 'aprobada' AND u.activo = TRUE AND u.rol <> 'admin' AND s.fecha_inicio <= ",
    );
    consulta.push_bind(hasta).push(" AND s.fecha_fin >= ").push_bind(desde);
    limitar_al_alcance(&mut consulta, alcance, actor_id, "s.departamento_id", "s.solicitante_id");
    consulta.push(" ORDER BY s.fecha_inicio, s.id");
    let filas = consulta.build_query_as::<SolicitudAprobada>().fetch_all(conexion).await?;
    Ok(filas)
}

/// Días de cupo de cada solicitud dentro de la ventana, en una sola consulta (fechas distintas y ordenadas).
pub async fn dias_de_cupo_de(
    conexion: &mut sqlx::MySqlConnection,
    solicitudes: &[u64],
    desde: NaiveDate,
    hasta: NaiveDate,
) -> Result<HashMap<u64, Vec<NaiveDate>>, ErrorApi> {
    fechas_por_registro(conexion, "cupos_solicitud", "solicitud_id", solicitudes, desde, hasta).await
}

/// Ausencias y tardanzas ya decididas que tocan la ventana, de personas activas que no son Admin, del alcance o propias.
pub async fn incidencias_decididas_entre(
    conexion: &mut sqlx::MySqlConnection,
    alcance: &Alcance,
    actor_id: u64,
    desde: NaiveDate,
    hasta: NaiveDate,
) -> Result<Vec<IncidenciaDecidida>, ErrorApi> {
    let mut consulta = QueryBuilder::new(
        "SELECT i.id, i.persona_id, CONCAT(u.nombre, ' ', u.apellido) AS persona_nombre, \
         i.departamento_id, d.nombre AS departamento_nombre, d.supervisor_id, i.tipo, i.fecha_inicio, \
         i.hora_inicio, i.hora_llegada, COALESCE(m.nombre, i.motivo_otro) AS motivo \
         FROM incidencias i \
         JOIN usuarios u ON u.id = i.persona_id \
         JOIN departamentos d ON d.id = i.departamento_id \
         LEFT JOIN motivos_incidencia m ON m.id = i.motivo_id \
         WHERE i.estado IN ('justificada', 'injustificada') AND u.activo = TRUE AND u.rol <> 'admin' AND i.fecha_inicio <= ",
    );
    consulta.push_bind(hasta).push(" AND i.fecha_fin >= ").push_bind(desde);
    limitar_al_alcance(&mut consulta, alcance, actor_id, "i.departamento_id", "i.persona_id");
    consulta.push(" ORDER BY i.fecha_inicio, i.id");
    let filas = consulta.build_query_as::<IncidenciaDecidida>().fetch_all(conexion).await?;
    Ok(filas)
}

/// Días guardados de cada ausencia dentro de la ventana, en una sola consulta (fechas distintas y ordenadas).
pub async fn dias_de_ausencias(
    conexion: &mut sqlx::MySqlConnection,
    incidencias: &[u64],
    desde: NaiveDate,
    hasta: NaiveDate,
) -> Result<HashMap<u64, Vec<NaiveDate>>, ErrorApi> {
    fechas_por_registro(conexion, "dias_incidencia", "incidencia_id", incidencias, desde, hasta).await
}

/// Horas extra confirmadas con algún tramo dentro de la ventana, de personas activas que no son Admin, del alcance o propias.
pub async fn horas_extra_confirmadas_entre(
    conexion: &mut sqlx::MySqlConnection,
    alcance: &Alcance,
    actor_id: u64,
    desde: NaiveDate,
    hasta: NaiveDate,
) -> Result<Vec<HorasExtraConfirmadas>, ErrorApi> {
    let mut consulta = QueryBuilder::new(
        "SELECT h.id, h.persona_id, CONCAT(u.nombre, ' ', u.apellido) AS persona_nombre, \
         h.departamento_id, d.nombre AS departamento_nombre, d.supervisor_id, h.inicio, h.fin \
         FROM horas_extra h \
         JOIN usuarios u ON u.id = h.persona_id \
         JOIN departamentos d ON d.id = h.departamento_id \
         WHERE h.estado = 'confirmada' AND u.activo = TRUE AND u.rol <> 'admin' \
         AND EXISTS (SELECT 1 FROM tramos_horas_extra t WHERE t.horas_extra_id = h.id AND t.fecha BETWEEN ",
    );
    consulta.push_bind(desde).push(" AND ").push_bind(hasta).push(")");
    limitar_al_alcance(&mut consulta, alcance, actor_id, "h.departamento_id", "h.persona_id");
    consulta.push(" ORDER BY h.inicio, h.id");
    let filas = consulta.build_query_as::<HorasExtraConfirmadas>().fetch_all(conexion).await?;
    Ok(filas)
}

/// Fechas de los tramos de cada registro de horas extra dentro de la ventana, en una sola consulta.
pub async fn fechas_de_tramos(
    conexion: &mut sqlx::MySqlConnection,
    registros: &[u64],
    desde: NaiveDate,
    hasta: NaiveDate,
) -> Result<HashMap<u64, Vec<NaiveDate>>, ErrorApi> {
    fechas_por_registro(conexion, "tramos_horas_extra", "horas_extra_id", registros, desde, hasta).await
}

/// Fechas distintas y ordenadas de cada registro dentro de la ventana, leídas de `tabla` en una sola consulta.
/// `tabla` y `columna_id` son constantes del repositorio, nunca texto del cliente.
async fn fechas_por_registro(
    conexion: &mut sqlx::MySqlConnection,
    tabla: &str,
    columna_id: &str,
    ids: &[u64],
    desde: NaiveDate,
    hasta: NaiveDate,
) -> Result<HashMap<u64, Vec<NaiveDate>>, ErrorApi> {
    let mut por_registro: HashMap<u64, Vec<NaiveDate>> = HashMap::new();
    if ids.is_empty() {
        return Ok(por_registro);
    }
    let mut consulta = QueryBuilder::new(format!("SELECT DISTINCT {columna_id}, fecha FROM {tabla} WHERE {columna_id} IN ("));
    let mut lista = consulta.separated(", ");
    for id in ids {
        lista.push_bind(*id);
    }
    consulta.push(") AND fecha BETWEEN ").push_bind(desde).push(" AND ").push_bind(hasta);
    consulta.push(format!(" ORDER BY {columna_id}, fecha"));
    let filas: Vec<(u64, NaiveDate)> = consulta.build_query_as().fetch_all(conexion).await?;
    for (id, fecha) in filas {
        por_registro.entry(id).or_default().push(fecha);
    }
    Ok(por_registro)
}
