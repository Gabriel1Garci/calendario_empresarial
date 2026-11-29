//! Patrón Repositorio: único lugar con el SQL de `feriados`; el resto del código pide datos por función.

use std::collections::HashSet;

use chrono::NaiveDate;

use crate::error::{es_clave_duplicada, ErrorApi};
use crate::feriados::modelo::Feriado;

/// Convierte el error 1062 (fecha repetida) en 409 `feriado_duplicado`.
fn traducir_error_de_unicidad(error: sqlx::Error) -> ErrorApi {
    if es_clave_duplicada(&error) {
        return ErrorApi::Conflicto {
            codigo: "feriado_duplicado",
            mensaje: "Ya hay un feriado registrado en esa fecha.".into(),
        };
    }
    ErrorApi::from(error)
}

/// Feriados de un año ordenados por fecha; con `solo_activos` omite los desactivados.
pub async fn listar_por_anio<'e, E: sqlx::MySqlExecutor<'e>>(
    ejecutor: E,
    anio: i32,
    solo_activos: bool,
) -> Result<Vec<Feriado>, ErrorApi> {
    let feriados = sqlx::query_as::<_, Feriado>(
        "SELECT id, fecha, nombre, activo, precargado FROM feriados \
         WHERE YEAR(fecha) = ? AND (? = FALSE OR activo = TRUE) ORDER BY fecha",
    )
    .bind(anio)
    .bind(solo_activos)
    .fetch_all(ejecutor)
    .await?;
    Ok(feriados)
}

/// Busca un feriado por id.
pub async fn buscar_por_id<'e, E: sqlx::MySqlExecutor<'e>>(ejecutor: E, id: u64) -> Result<Option<Feriado>, ErrorApi> {
    let feriado =
        sqlx::query_as::<_, Feriado>("SELECT id, fecha, nombre, activo, precargado FROM feriados WHERE id = ?")
            .bind(id)
            .fetch_optional(ejecutor)
            .await?;
    Ok(feriado)
}

/// Busca un feriado bloqueando su fila hasta el final de la transacción.
pub async fn buscar_por_id_para_actualizar(
    conexion: &mut sqlx::MySqlConnection,
    id: u64,
) -> Result<Option<Feriado>, ErrorApi> {
    let feriado = sqlx::query_as::<_, Feriado>(
        "SELECT id, fecha, nombre, activo, precargado FROM feriados WHERE id = ? FOR UPDATE",
    )
    .bind(id)
    .fetch_optional(conexion)
    .await?;
    Ok(feriado)
}

/// Inserta un feriado (no precargado) y devuelve su id.
pub async fn insertar<'e, E: sqlx::MySqlExecutor<'e>>(
    ejecutor: E,
    fecha: NaiveDate,
    nombre: &str,
    activo: bool,
) -> Result<u64, ErrorApi> {
    let resultado = sqlx::query(
        "INSERT INTO feriados (fecha, nombre, activo, precargado, creado_en, actualizado_en) \
         VALUES (?, ?, ?, FALSE, UTC_TIMESTAMP(3), UTC_TIMESTAMP(3))",
    )
    .bind(fecha)
    .bind(nombre)
    .bind(activo)
    .execute(ejecutor)
    .await
    .map_err(traducir_error_de_unicidad)?;
    Ok(resultado.last_insert_id())
}

/// Reemplaza fecha, nombre y estado de un feriado.
pub async fn actualizar<'e, E: sqlx::MySqlExecutor<'e>>(
    ejecutor: E,
    id: u64,
    fecha: NaiveDate,
    nombre: &str,
    activo: bool,
) -> Result<(), ErrorApi> {
    sqlx::query("UPDATE feriados SET fecha = ?, nombre = ?, activo = ?, actualizado_en = UTC_TIMESTAMP(3) WHERE id = ?")
        .bind(fecha)
        .bind(nombre)
        .bind(activo)
        .bind(id)
        .execute(ejecutor)
        .await
        .map_err(traducir_error_de_unicidad)?;
    Ok(())
}

/// Fechas de los feriados activos entre `desde` y `hasta` (ambas incluidas).
pub async fn feriados_activos_entre<'e, E: sqlx::MySqlExecutor<'e>>(
    ejecutor: E,
    desde: NaiveDate,
    hasta: NaiveDate,
) -> Result<HashSet<NaiveDate>, ErrorApi> {
    let filas: Vec<(NaiveDate,)> = sqlx::query_as("SELECT fecha FROM feriados WHERE activo = TRUE AND fecha BETWEEN ? AND ?")
        .bind(desde)
        .bind(hasta)
        .fetch_all(ejecutor)
        .await?;
    Ok(filas.into_iter().map(|(fecha,)| fecha).collect())
}

/// Feriados activos entre `desde` y `hasta` (ambas incluidas) con su nombre, por fecha.
pub async fn feriados_con_nombre_entre<'e, E: sqlx::MySqlExecutor<'e>>(
    ejecutor: E,
    desde: NaiveDate,
    hasta: NaiveDate,
) -> Result<Vec<(NaiveDate, String)>, ErrorApi> {
    let filas: Vec<(NaiveDate, String)> =
        sqlx::query_as("SELECT fecha, nombre FROM feriados WHERE activo = TRUE AND fecha BETWEEN ? AND ? ORDER BY fecha")
            .bind(desde)
            .bind(hasta)
            .fetch_all(ejecutor)
            .await?;
    Ok(filas)
}
