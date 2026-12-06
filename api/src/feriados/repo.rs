//! Patrón Repositorio: único lugar con el SQL de `feriados`; el resto del código pide datos por función.

use std::collections::HashSet;

use chrono::{Datelike, NaiveDate};

use crate::error::{es_clave_duplicada, ErrorApi};
use crate::feriados::modelo::Feriado;
use crate::feriados::reglas::ocurrencias_entre;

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
/// Los recurrentes de años anteriores (o de este) aparecen con la `fecha` proyectada al año pedido.
pub async fn listar_por_anio<'e, E: sqlx::MySqlExecutor<'e>>(
    ejecutor: E,
    anio: i32,
    solo_activos: bool,
) -> Result<Vec<Feriado>, ErrorApi> {
    let filas = sqlx::query_as::<_, Feriado>(
        "SELECT id, fecha, nombre, activo, precargado, recurrente FROM feriados \
         WHERE ((recurrente = FALSE AND YEAR(fecha) = ?) OR (recurrente = TRUE AND YEAR(fecha) <= ?)) \
         AND (? = FALSE OR activo = TRUE)",
    )
    .bind(anio)
    .bind(anio)
    .bind(solo_activos)
    .fetch_all(ejecutor)
    .await?;
    let mut feriados: Vec<Feriado> = filas
        .into_iter()
        .filter_map(|feriado| {
            let fecha = if feriado.recurrente {
                NaiveDate::from_ymd_opt(anio, feriado.fecha.month(), feriado.fecha.day())?
            } else {
                feriado.fecha
            };
            Some(Feriado { fecha, ..feriado })
        })
        .collect();
    feriados.sort_by_key(|feriado| (feriado.fecha, feriado.id));
    Ok(feriados)
}

/// Todas las filas (fecha guardada y si es recurrente), activas o no, bloqueadas hasta el final de la transacción.
/// Sirve para detectar choques de fechas al crear o editar.
pub async fn fechas_para_validar_choques(
    conexion: &mut sqlx::MySqlConnection,
) -> Result<Vec<(u64, NaiveDate, bool)>, ErrorApi> {
    let filas = sqlx::query_as("SELECT id, fecha, recurrente FROM feriados FOR UPDATE").fetch_all(conexion).await?;
    Ok(filas)
}

/// Busca un feriado por id.
pub async fn buscar_por_id<'e, E: sqlx::MySqlExecutor<'e>>(ejecutor: E, id: u64) -> Result<Option<Feriado>, ErrorApi> {
    let feriado =
        sqlx::query_as::<_, Feriado>("SELECT id, fecha, nombre, activo, precargado, recurrente FROM feriados WHERE id = ?")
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
        "SELECT id, fecha, nombre, activo, precargado, recurrente FROM feriados WHERE id = ? FOR UPDATE",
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
    recurrente: bool,
) -> Result<u64, ErrorApi> {
    let resultado = sqlx::query(
        "INSERT INTO feriados (fecha, nombre, activo, precargado, recurrente, creado_en, actualizado_en) \
         VALUES (?, ?, ?, FALSE, ?, UTC_TIMESTAMP(3), UTC_TIMESTAMP(3))",
    )
    .bind(fecha)
    .bind(nombre)
    .bind(activo)
    .bind(recurrente)
    .execute(ejecutor)
    .await
    .map_err(traducir_error_de_unicidad)?;
    Ok(resultado.last_insert_id())
}

/// Reemplaza fecha, nombre, estado y recurrencia de un feriado.
pub async fn actualizar<'e, E: sqlx::MySqlExecutor<'e>>(
    ejecutor: E,
    id: u64,
    fecha: NaiveDate,
    nombre: &str,
    activo: bool,
    recurrente: bool,
) -> Result<(), ErrorApi> {
    sqlx::query(
        "UPDATE feriados SET fecha = ?, nombre = ?, activo = ?, recurrente = ?, actualizado_en = UTC_TIMESTAMP(3) \
         WHERE id = ?",
    )
        .bind(fecha)
        .bind(nombre)
        .bind(activo)
        .bind(recurrente)
        .bind(id)
        .execute(ejecutor)
        .await
        .map_err(traducir_error_de_unicidad)?;
    Ok(())
}

/// Feriados activos entre `desde` y `hasta` (ambas incluidas) con su nombre, por fecha; incluye las ocurrencias de
/// los recurrentes.
pub async fn feriados_con_nombre_entre<'e, E: sqlx::MySqlExecutor<'e>>(
    ejecutor: E,
    desde: NaiveDate,
    hasta: NaiveDate,
) -> Result<Vec<(NaiveDate, String)>, ErrorApi> {
    let filas: Vec<(NaiveDate, String, bool)> = sqlx::query_as(
        "SELECT fecha, nombre, recurrente FROM feriados WHERE activo = TRUE \
         AND ((recurrente = FALSE AND fecha BETWEEN ? AND ?) OR (recurrente = TRUE AND YEAR(fecha) <= YEAR(?)))",
    )
    .bind(desde)
    .bind(hasta)
    .bind(hasta)
    .fetch_all(ejecutor)
    .await?;
    let mut feriados: Vec<(NaiveDate, String)> = filas
        .into_iter()
        .flat_map(|(fecha, nombre, recurrente)| {
            ocurrencias_entre(fecha, recurrente, desde, hasta).into_iter().map(move |dia| (dia, nombre.clone()))
        })
        .collect();
    feriados.sort();
    Ok(feriados)
}

/// Fechas de los feriados activos entre `desde` y `hasta` (ambas incluidas), con las de los recurrentes.
pub async fn feriados_activos_entre<'e, E: sqlx::MySqlExecutor<'e>>(
    ejecutor: E,
    desde: NaiveDate,
    hasta: NaiveDate,
) -> Result<HashSet<NaiveDate>, ErrorApi> {
    let feriados = feriados_con_nombre_entre(ejecutor, desde, hasta).await?;
    Ok(feriados.into_iter().map(|(fecha, _)| fecha).collect())
}
