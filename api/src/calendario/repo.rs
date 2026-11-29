//! Patrón Repositorio: único lugar con el SQL del calendario (solo lectura); el resto del código pide datos por función.

use std::collections::HashMap;

use chrono::NaiveDate;
use sqlx::QueryBuilder;

use crate::calendario::modelo::SolicitudAprobada;
use crate::calendario::reglas::Alcance;
use crate::error::ErrorApi;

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
    if let Alcance::Departamento(departamento_id) = alcance {
        consulta.push(" AND (s.departamento_id = ").push_bind(*departamento_id);
        consulta.push(" OR s.solicitante_id = ").push_bind(actor_id).push(")");
    }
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
    let mut por_solicitud: HashMap<u64, Vec<NaiveDate>> = HashMap::new();
    if solicitudes.is_empty() {
        return Ok(por_solicitud);
    }
    let mut consulta = QueryBuilder::new("SELECT DISTINCT solicitud_id, fecha FROM cupos_solicitud WHERE solicitud_id IN (");
    let mut ids = consulta.separated(", ");
    for id in solicitudes {
        ids.push_bind(*id);
    }
    consulta.push(") AND fecha BETWEEN ").push_bind(desde).push(" AND ").push_bind(hasta);
    consulta.push(" ORDER BY solicitud_id, fecha");
    let filas: Vec<(u64, NaiveDate)> = consulta.build_query_as().fetch_all(conexion).await?;
    for (solicitud_id, fecha) in filas {
        por_solicitud.entry(solicitud_id).or_default().push(fecha);
    }
    Ok(por_solicitud)
}
