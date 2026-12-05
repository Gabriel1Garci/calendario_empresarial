//! Patrón Repositorio (solo lectura): el SQL del panel de Gerencia, una consulta agregada por sección para no hacer
//! N+1. Todo valor va con `bind`; el filtro de departamento se agrega a la consulta cuando se pide.

use chrono::NaiveDate;
use sqlx::{MySqlConnection, QueryBuilder};

use crate::error::ErrorApi;
use crate::gerencia::modelo::{FilaHorasExtra, FilaPendiente, FilaPersonaConSaldo, FilaRanking};

/// Ranking en una consulta: por persona, ausencias (días), tardanzas, días de permiso y franjas de permiso por horas,
/// solo de registros decididos con fecha dentro del período; deja fuera a quien no tiene nada. Filtra por departamento actual.
pub async fn ranking_del_periodo(
    conexion: &mut MySqlConnection,
    desde: NaiveDate,
    hasta: NaiveDate,
    departamento_id: Option<u64>,
) -> Result<Vec<FilaRanking>, ErrorApi> {
    let mut consulta = QueryBuilder::new(
        "SELECT u.id AS persona_id, CONCAT(u.nombre, ' ', u.apellido) AS nombre_completo, \
         u.departamento_id, d.nombre AS departamento_nombre, \
         CAST(COALESCE(a.justificadas, 0) AS SIGNED) AS ausencias_justificadas, \
         CAST(COALESCE(a.injustificadas, 0) AS SIGNED) AS ausencias_injustificadas, \
         CAST(COALESCE(t.cantidad, 0) AS SIGNED) AS tardanzas, \
         CAST(COALESCE(t.minutos, 0) AS SIGNED) AS minutos_tardanza, \
         CAST(COALESCE(p.dias, 0) AS SIGNED) AS dias_permiso, \
         CAST(COALESCE(p.franjas, 0) AS SIGNED) AS franjas_permiso \
         FROM usuarios u \
         LEFT JOIN departamentos d ON d.id = u.departamento_id \
         LEFT JOIN (SELECT di.persona_id, SUM(i.estado = 'justificada') AS justificadas, \
             SUM(i.estado = 'injustificada') AS injustificadas \
             FROM dias_incidencia di JOIN incidencias i ON i.id = di.incidencia_id \
             WHERE i.tipo = 'ausencia' AND i.estado IN ('justificada', 'injustificada') AND di.fecha BETWEEN ",
    );
    consulta.push_bind(desde).push(" AND ").push_bind(hasta);
    consulta.push(
        " GROUP BY di.persona_id) a ON a.persona_id = u.id \
         LEFT JOIN (SELECT persona_id, COUNT(*) AS cantidad, SUM(COALESCE(minutos, 0)) AS minutos \
             FROM incidencias WHERE tipo = 'tardanza' AND estado IN ('justificada', 'injustificada') \
             AND fecha_inicio BETWEEN ",
    );
    consulta.push_bind(desde).push(" AND ").push_bind(hasta);
    consulta.push(
        " GROUP BY persona_id) t ON t.persona_id = u.id \
         LEFT JOIN (SELECT s.solicitante_id, \
             SUM(s.tipo = 'permiso_dia' AND c.franja_inicio IS NULL) AS dias, \
             SUM(s.tipo = 'permiso_horas' AND c.franja_inicio IS NOT NULL) AS franjas \
             FROM cupos_solicitud c JOIN solicitudes s ON s.id = c.solicitud_id \
             WHERE s.estado = 'aprobada' AND s.tipo IN ('permiso_dia', 'permiso_horas') AND c.fecha BETWEEN ",
    );
    consulta.push_bind(desde).push(" AND ").push_bind(hasta);
    consulta.push(
        " GROUP BY s.solicitante_id) p ON p.solicitante_id = u.id \
         WHERE (COALESCE(a.justificadas, 0) + COALESCE(a.injustificadas, 0) + COALESCE(t.cantidad, 0) \
             + COALESCE(p.dias, 0) + COALESCE(p.franjas, 0)) > 0",
    );
    if let Some(id) = departamento_id {
        consulta.push(" AND u.departamento_id = ").push_bind(id);
    }
    Ok(consulta.build_query_as::<FilaRanking>().fetch_all(conexion).await?)
}

/// Horas extra pagadas, agrupadas por el departamento copiado en el recibo: líneas `horas_extra` y `ajuste` cuyos
/// orígenes son todos tramos de horas extra, de quincenas cerradas cuyo inicio cae en el período. Por nombre.
pub async fn horas_extra_pagadas(
    conexion: &mut MySqlConnection,
    desde: NaiveDate,
    hasta: NaiveDate,
    nombre_de_departamento: Option<&str>,
) -> Result<Vec<FilaHorasExtra>, ErrorApi> {
    let mut consulta = QueryBuilder::new(
        "SELECT r.departamento, CAST(COALESCE(SUM(l.cantidad), 0) AS DECIMAL(14,4)) AS horas, \
         CAST(COALESCE(SUM(l.monto), 0) AS DECIMAL(14,2)) AS monto \
         FROM lineas_recibo l JOIN recibos r ON r.id = l.recibo_id JOIN planillas p ON p.id = r.planilla_id \
         WHERE p.tipo = 'quincena' AND p.estado = 'cerrada' AND p.inicio BETWEEN ",
    );
    consulta.push_bind(desde).push(" AND ").push_bind(hasta);
    consulta.push(
        " AND (l.clase = 'horas_extra' OR (l.clase = 'ajuste' \
             AND EXISTS (SELECT 1 FROM origenes_linea o WHERE o.linea_id = l.id) \
             AND NOT EXISTS (SELECT 1 FROM origenes_linea o WHERE o.linea_id = l.id AND o.tipo_registro <> 'tramo_horas_extra')))",
    );
    if let Some(nombre) = nombre_de_departamento {
        consulta.push(" AND r.departamento = ").push_bind(nombre.to_string());
    }
    consulta.push(" GROUP BY r.departamento ORDER BY r.departamento");
    Ok(consulta.build_query_as::<FilaHorasExtra>().fetch_all(conexion).await?)
}

/// Personas activas con rol colaborador, supervisor o RRHH (las que tienen saldo), con su departamento actual.
pub async fn personas_con_saldo(
    conexion: &mut MySqlConnection,
    departamento_id: Option<u64>,
) -> Result<Vec<FilaPersonaConSaldo>, ErrorApi> {
    let mut consulta = QueryBuilder::new(
        "SELECT u.id, CONCAT(u.nombre, ' ', u.apellido) AS nombre_completo, u.departamento_id, d.nombre AS departamento_nombre \
         FROM usuarios u LEFT JOIN departamentos d ON d.id = u.departamento_id \
         WHERE u.activo = TRUE AND u.rol IN ('colaborador', 'supervisor', 'rrhh')",
    );
    if let Some(id) = departamento_id {
        consulta.push(" AND u.departamento_id = ").push_bind(id);
    }
    Ok(consulta.build_query_as::<FilaPersonaConSaldo>().fetch_all(conexion).await?)
}

/// Solicitudes pendientes de supervisor o de RRHH, la más vieja primero; filtra por el departamento de la solicitud.
pub async fn solicitudes_pendientes(
    conexion: &mut MySqlConnection,
    departamento_id: Option<u64>,
) -> Result<Vec<FilaPendiente>, ErrorApi> {
    let mut consulta = QueryBuilder::new(
        "SELECT s.id, s.solicitante_id AS persona_id, CONCAT(u.nombre, ' ', u.apellido) AS persona_nombre, \
         s.departamento_id, d.nombre AS departamento_nombre, s.tipo, s.estado, s.enviada_en \
         FROM solicitudes s JOIN usuarios u ON u.id = s.solicitante_id JOIN departamentos d ON d.id = s.departamento_id \
         WHERE s.estado IN ('pendiente_supervisor', 'pendiente_rrhh')",
    );
    if let Some(id) = departamento_id {
        consulta.push(" AND s.departamento_id = ").push_bind(id);
    }
    consulta.push(" ORDER BY s.enviada_en, s.id");
    Ok(consulta.build_query_as::<FilaPendiente>().fetch_all(conexion).await?)
}
