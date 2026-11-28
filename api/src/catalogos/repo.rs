//! Patrón Repositorio: único lugar con el SQL de `tipos_permiso`, `motivos_incidencia` y de la configuración
//! de recargos (`configuracion`); el resto del código pide datos por función.

use crate::catalogos::modelo::{MotivoIncidencia, TipoPermiso};
use crate::error::{es_clave_duplicada, ErrorApi};
use crate::horas_extra::ConfiguracionRecargos;

/// Clave de la fila de `configuracion` que guarda los recargos de horas extra.
pub const CLAVE_RECARGOS: &str = "recargos_horas_extra";

/// Convierte el error 1062 (nombre repetido) en 409 `nombre_duplicado`.
fn traducir_error_de_unicidad(error: sqlx::Error) -> ErrorApi {
    if es_clave_duplicada(&error) {
        return ErrorApi::Conflicto { codigo: "nombre_duplicado", mensaje: "Ya existe un registro con ese nombre.".into() };
    }
    ErrorApi::from(error)
}

// ---------- Tipos de permiso ----------

/// Tipos de permiso ordenados por nombre; con `solo_activos` omite los desactivados.
pub async fn listar_tipos<'e, E: sqlx::MySqlExecutor<'e>>(
    ejecutor: E,
    solo_activos: bool,
) -> Result<Vec<TipoPermiso>, ErrorApi> {
    let tipos = sqlx::query_as::<_, TipoPermiso>(
        "SELECT id, nombre, con_goce_por_defecto, activo FROM tipos_permiso \
         WHERE (? = FALSE OR activo = TRUE) ORDER BY nombre",
    )
    .bind(solo_activos)
    .fetch_all(ejecutor)
    .await?;
    Ok(tipos)
}

/// Busca un tipo de permiso por id.
pub async fn buscar_tipo<'e, E: sqlx::MySqlExecutor<'e>>(ejecutor: E, id: u64) -> Result<Option<TipoPermiso>, ErrorApi> {
    let tipo = sqlx::query_as::<_, TipoPermiso>(
        "SELECT id, nombre, con_goce_por_defecto, activo FROM tipos_permiso WHERE id = ?",
    )
    .bind(id)
    .fetch_optional(ejecutor)
    .await?;
    Ok(tipo)
}

/// Busca un tipo de permiso bloqueando su fila hasta el final de la transacción.
pub async fn buscar_tipo_para_actualizar(
    conexion: &mut sqlx::MySqlConnection,
    id: u64,
) -> Result<Option<TipoPermiso>, ErrorApi> {
    let tipo = sqlx::query_as::<_, TipoPermiso>(
        "SELECT id, nombre, con_goce_por_defecto, activo FROM tipos_permiso WHERE id = ? FOR UPDATE",
    )
    .bind(id)
    .fetch_optional(conexion)
    .await?;
    Ok(tipo)
}

/// Inserta un tipo de permiso y devuelve su id.
pub async fn insertar_tipo<'e, E: sqlx::MySqlExecutor<'e>>(
    ejecutor: E,
    nombre: &str,
    con_goce_por_defecto: bool,
    activo: bool,
) -> Result<u64, ErrorApi> {
    let resultado = sqlx::query(
        "INSERT INTO tipos_permiso (nombre, con_goce_por_defecto, activo, creado_en, actualizado_en) \
         VALUES (?, ?, ?, UTC_TIMESTAMP(3), UTC_TIMESTAMP(3))",
    )
    .bind(nombre)
    .bind(con_goce_por_defecto)
    .bind(activo)
    .execute(ejecutor)
    .await
    .map_err(traducir_error_de_unicidad)?;
    Ok(resultado.last_insert_id())
}

/// Reemplaza nombre, goce por defecto y estado de un tipo de permiso.
pub async fn actualizar_tipo<'e, E: sqlx::MySqlExecutor<'e>>(
    ejecutor: E,
    id: u64,
    nombre: &str,
    con_goce_por_defecto: bool,
    activo: bool,
) -> Result<(), ErrorApi> {
    sqlx::query(
        "UPDATE tipos_permiso SET nombre = ?, con_goce_por_defecto = ?, activo = ?, actualizado_en = UTC_TIMESTAMP(3) \
         WHERE id = ?",
    )
    .bind(nombre)
    .bind(con_goce_por_defecto)
    .bind(activo)
    .bind(id)
    .execute(ejecutor)
    .await
    .map_err(traducir_error_de_unicidad)?;
    Ok(())
}

// ---------- Motivos de incidencia ----------

/// Motivos ordenados por nombre; con `solo_activos` omite los desactivados.
pub async fn listar_motivos<'e, E: sqlx::MySqlExecutor<'e>>(
    ejecutor: E,
    solo_activos: bool,
) -> Result<Vec<MotivoIncidencia>, ErrorApi> {
    let motivos = sqlx::query_as::<_, MotivoIncidencia>(
        "SELECT id, nombre, activo FROM motivos_incidencia WHERE (? = FALSE OR activo = TRUE) ORDER BY nombre",
    )
    .bind(solo_activos)
    .fetch_all(ejecutor)
    .await?;
    Ok(motivos)
}

/// Busca un motivo por id.
pub async fn buscar_motivo<'e, E: sqlx::MySqlExecutor<'e>>(
    ejecutor: E,
    id: u64,
) -> Result<Option<MotivoIncidencia>, ErrorApi> {
    let motivo = sqlx::query_as::<_, MotivoIncidencia>("SELECT id, nombre, activo FROM motivos_incidencia WHERE id = ?")
        .bind(id)
        .fetch_optional(ejecutor)
        .await?;
    Ok(motivo)
}

/// Busca un motivo bloqueando su fila hasta el final de la transacción.
pub async fn buscar_motivo_para_actualizar(
    conexion: &mut sqlx::MySqlConnection,
    id: u64,
) -> Result<Option<MotivoIncidencia>, ErrorApi> {
    let motivo = sqlx::query_as::<_, MotivoIncidencia>(
        "SELECT id, nombre, activo FROM motivos_incidencia WHERE id = ? FOR UPDATE",
    )
    .bind(id)
    .fetch_optional(conexion)
    .await?;
    Ok(motivo)
}

/// Inserta un motivo y devuelve su id.
pub async fn insertar_motivo<'e, E: sqlx::MySqlExecutor<'e>>(
    ejecutor: E,
    nombre: &str,
    activo: bool,
) -> Result<u64, ErrorApi> {
    let resultado = sqlx::query(
        "INSERT INTO motivos_incidencia (nombre, activo, creado_en, actualizado_en) \
         VALUES (?, ?, UTC_TIMESTAMP(3), UTC_TIMESTAMP(3))",
    )
    .bind(nombre)
    .bind(activo)
    .execute(ejecutor)
    .await
    .map_err(traducir_error_de_unicidad)?;
    Ok(resultado.last_insert_id())
}

/// Reemplaza nombre y estado de un motivo.
pub async fn actualizar_motivo<'e, E: sqlx::MySqlExecutor<'e>>(
    ejecutor: E,
    id: u64,
    nombre: &str,
    activo: bool,
) -> Result<(), ErrorApi> {
    sqlx::query("UPDATE motivos_incidencia SET nombre = ?, activo = ?, actualizado_en = UTC_TIMESTAMP(3) WHERE id = ?")
        .bind(nombre)
        .bind(activo)
        .bind(id)
        .execute(ejecutor)
        .await
        .map_err(traducir_error_de_unicidad)?;
    Ok(())
}

// ---------- Recargos de horas extra ----------

/// Lee los recargos guardados; si RRHH nunca los cambió, devuelve los valores de fábrica. La leen las rebanadas 5 y 6.
pub async fn leer_recargos<'e, E: sqlx::MySqlExecutor<'e>>(ejecutor: E) -> Result<ConfiguracionRecargos, ErrorApi> {
    // La columna JSON de MariaDB es texto: se lee como texto y se interpreta aquí.
    let fila: Option<(String,)> = sqlx::query_as("SELECT CAST(valor AS CHAR) FROM configuracion WHERE clave = ?")
        .bind(CLAVE_RECARGOS)
        .fetch_optional(ejecutor)
        .await?;
    interpretar_recargos(fila)
}

/// Igual que `leer_recargos`, pero bloquea la fila hasta el final de la transacción (si existe).
pub async fn leer_recargos_para_actualizar(
    conexion: &mut sqlx::MySqlConnection,
) -> Result<ConfiguracionRecargos, ErrorApi> {
    let fila: Option<(String,)> =
        sqlx::query_as("SELECT CAST(valor AS CHAR) FROM configuracion WHERE clave = ? FOR UPDATE")
            .bind(CLAVE_RECARGOS)
            .fetch_optional(conexion)
            .await?;
    interpretar_recargos(fila)
}

/// Interpreta el texto JSON guardado (o los valores de fábrica si no hay fila).
fn interpretar_recargos(fila: Option<(String,)>) -> Result<ConfiguracionRecargos, ErrorApi> {
    match fila {
        None => Ok(ConfiguracionRecargos::default()),
        Some((texto,)) => serde_json::from_str(&texto)
            .map_err(|error| ErrorApi::Interno(anyhow::anyhow!("recargos guardados inválidos: {error}"))),
    }
}

/// Guarda los recargos (inserta la fila o la reemplaza).
pub async fn guardar_recargos(
    conexion: &mut sqlx::MySqlConnection,
    recargos: &ConfiguracionRecargos,
) -> Result<(), ErrorApi> {
    let texto = serde_json::to_string(recargos)
        .map_err(|error| ErrorApi::Interno(anyhow::anyhow!("no se pudieron serializar los recargos: {error}")))?;
    sqlx::query(
        "INSERT INTO configuracion (clave, valor, actualizado_en) VALUES (?, ?, UTC_TIMESTAMP(3)) \
         ON DUPLICATE KEY UPDATE valor = VALUES(valor), actualizado_en = VALUES(actualizado_en)",
    )
    .bind(CLAVE_RECARGOS)
    .bind(texto)
    .execute(conexion)
    .await?;
    Ok(())
}
