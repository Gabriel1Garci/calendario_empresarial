//! Patrón Repositorio (con modelo de lectura): único lugar con el SQL de `ajustes_saldo` y de la consulta de solo
//! lectura que une usuarios, solicitudes y ajustes para calcular saldos. No depende del módulo `solicitudes`.

use std::collections::HashMap;

use rust_decimal::Decimal;
use sqlx::{MySqlConnection, QueryBuilder};

use crate::error::ErrorApi;
use crate::saldo::modelo::{AjusteFila, DatosDeSaldo, EmpleadoFila};

/// Columnas y uniones de un empleado: persona activa con rol colaborador, supervisor o RRHH.
const SELECT_EMPLEADO: &str = "SELECT u.id, CONCAT(u.nombre, ' ', u.apellido) AS nombre_completo, u.cedula, u.rol, \
     u.departamento_id, d.nombre AS departamento_nombre, u.fecha_ingreso, u.salario_mensual \
     FROM usuarios u LEFT JOIN departamentos d ON d.id = u.departamento_id \
     WHERE u.activo = TRUE AND u.rol IN ('colaborador', 'supervisor', 'rrhh')";

/// Agrega al constructor la lista `(?, ?, ...)` con un `bind` por id.
fn agregar_lista_de_ids(consulta: &mut QueryBuilder<'_, sqlx::MySql>, ids: &[u64]) {
    consulta.push("(");
    let mut separador = consulta.separated(", ");
    for id in ids {
        separador.push_bind(*id);
    }
    consulta.push(")");
}

/// Datos de saldo de varias personas en UNA consulta: fecha de ingreso, días tomados (vacaciones aprobadas), días en
/// trámite (pendientes) y suma de ajustes. Son subconsultas agregadas por persona para no multiplicar filas.
/// Los días se cuentan en días calendario (ambos extremos). `ids` vacío devuelve un mapa vacío.
pub async fn saldos_de(conexion: &mut MySqlConnection, ids: &[u64]) -> Result<HashMap<u64, DatosDeSaldo>, ErrorApi> {
    if ids.is_empty() {
        return Ok(HashMap::new());
    }
    let mut consulta = QueryBuilder::new(
        "SELECT u.id, u.fecha_ingreso, \
         CAST(COALESCE(v.tomados, 0) AS DECIMAL(12,2)), \
         CAST(COALESCE(v.en_tramite, 0) AS DECIMAL(12,2)), \
         CAST(COALESCE(a.ajustes, 0) AS DECIMAL(12,2)) \
         FROM usuarios u \
         LEFT JOIN (SELECT solicitante_id, \
             SUM(CASE WHEN estado = 'aprobada' THEN DATEDIFF(fecha_fin, fecha_inicio) + 1 ELSE 0 END) AS tomados, \
             SUM(CASE WHEN estado IN ('pendiente_supervisor', 'pendiente_rrhh') THEN DATEDIFF(fecha_fin, fecha_inicio) + 1 ELSE 0 END) AS en_tramite \
             FROM solicitudes WHERE tipo = 'vacaciones' AND solicitante_id IN ",
    );
    agregar_lista_de_ids(&mut consulta, ids);
    consulta.push(
        " GROUP BY solicitante_id) v ON v.solicitante_id = u.id \
         LEFT JOIN (SELECT usuario_id, SUM(dias) AS ajustes FROM ajustes_saldo WHERE usuario_id IN ",
    );
    agregar_lista_de_ids(&mut consulta, ids);
    consulta.push(" GROUP BY usuario_id) a ON a.usuario_id = u.id WHERE u.id IN ");
    agregar_lista_de_ids(&mut consulta, ids);
    let filas = consulta
        .build_query_as::<(u64, Option<chrono::NaiveDate>, Decimal, Decimal, Decimal)>()
        .fetch_all(conexion)
        .await?;
    Ok(filas
        .into_iter()
        .map(|(id, fecha_ingreso, tomados, en_tramite, ajustes)| {
            (id, DatosDeSaldo { fecha_ingreso, tomados, en_tramite, ajustes })
        })
        .collect())
}

/// Ajustes de una persona, el más reciente primero, con el nombre de quien los registró.
pub async fn ajustes_de(conexion: &mut MySqlConnection, usuario_id: u64) -> Result<Vec<AjusteFila>, ErrorApi> {
    let filas = sqlx::query_as::<_, AjusteFila>(
        "SELECT a.id, a.dias, a.motivo, CONCAT(r.nombre, ' ', r.apellido) AS registrado_por, a.creado_en \
         FROM ajustes_saldo a JOIN usuarios r ON r.id = a.registrado_por \
         WHERE a.usuario_id = ? ORDER BY a.creado_en DESC, a.id DESC",
    )
    .bind(usuario_id)
    .fetch_all(conexion)
    .await?;
    Ok(filas)
}

/// Inserta un ajuste (ya validado) y devuelve su id.
pub async fn insertar_ajuste(
    conexion: &mut MySqlConnection,
    usuario_id: u64,
    dias: Decimal,
    motivo: &str,
    registrado_por: u64,
) -> Result<u64, ErrorApi> {
    let resultado = sqlx::query(
        "INSERT INTO ajustes_saldo (usuario_id, dias, motivo, registrado_por, creado_en) \
         VALUES (?, ?, ?, ?, UTC_TIMESTAMP(3))",
    )
    .bind(usuario_id)
    .bind(dias)
    .bind(motivo)
    .bind(registrado_por)
    .execute(conexion)
    .await?;
    Ok(resultado.last_insert_id())
}

/// Escapa `\`, `%` y `_` para que el texto buscado se compare literalmente dentro de un `LIKE`.
fn patron_like(texto: &str) -> String {
    let escapado = texto.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_");
    format!("%{escapado}%")
}

/// Cantidad de empleados que coinciden con la búsqueda (nombre completo o cédula; vacía = todos).
pub async fn contar_empleados(conexion: &mut MySqlConnection, buscar: &str) -> Result<u64, ErrorApi> {
    let patron = patron_like(buscar);
    let (total,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM usuarios u WHERE u.activo = TRUE AND u.rol IN ('colaborador', 'supervisor', 'rrhh') \
         AND (CONCAT(u.nombre, ' ', u.apellido) LIKE ? OR u.cedula LIKE ?)",
    )
    .bind(&patron)
    .bind(&patron)
    .fetch_one(conexion)
    .await?;
    Ok(u64::try_from(total).unwrap_or(0))
}

/// Una página de empleados por apellido, nombre e id, filtrada por la búsqueda.
pub async fn listar_empleados(
    conexion: &mut MySqlConnection,
    buscar: &str,
    limite: u64,
    desplazamiento: u64,
) -> Result<Vec<EmpleadoFila>, ErrorApi> {
    let patron = patron_like(buscar);
    let sql = format!(
        "{SELECT_EMPLEADO} AND (CONCAT(u.nombre, ' ', u.apellido) LIKE ? OR u.cedula LIKE ?) \
         ORDER BY u.apellido, u.nombre, u.id LIMIT ? OFFSET ?"
    );
    let filas = sqlx::query_as::<_, EmpleadoFila>(&sql)
        .bind(&patron)
        .bind(&patron)
        .bind(limite)
        .bind(desplazamiento)
        .fetch_all(conexion)
        .await?;
    Ok(filas)
}

/// Un empleado por id; `None` si no existe, está inactivo o su rol no pide días (gerencia, admin).
pub async fn empleado_por_id(conexion: &mut MySqlConnection, id: u64) -> Result<Option<EmpleadoFila>, ErrorApi> {
    let sql = format!("{SELECT_EMPLEADO} AND u.id = ?");
    let fila = sqlx::query_as::<_, EmpleadoFila>(&sql).bind(id).fetch_optional(conexion).await?;
    Ok(fila)
}
