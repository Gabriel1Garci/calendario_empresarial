//! Patrón Repositorio para la tabla `sesiones`: crear, validar y cerrar sesiones.
//! El cliente guarda el token en claro (cookie); aquí solo se persiste su hash SHA-256.

use crate::auth::token::{generar_token, hash_token};
use crate::error::ErrorApi;

/// Crea una sesión para el usuario y devuelve el token en claro (única vez que existe fuera del cliente).
pub async fn crear(pool: &sqlx::MySqlPool, usuario_id: u64) -> Result<String, ErrorApi> {
    let token = generar_token();
    sqlx::query(
        "INSERT INTO sesiones (hash_token, usuario_id, creada_en, ultima_actividad) \
         VALUES (?, ?, UTC_TIMESTAMP(3), UTC_TIMESTAMP(3))",
    )
    .bind(hash_token(&token))
    .bind(usuario_id)
    .execute(pool)
    .await?;
    Ok(token)
}

/// Devuelve el usuario dueño de la sesión si existe y tuvo actividad en las últimas 8 horas.
/// Si no es vigente se borra la fila (si estaba vencida) y se devuelve `None`.
pub async fn usuario_de_sesion_vigente(pool: &sqlx::MySqlPool, token: &str) -> Result<Option<u64>, ErrorApi> {
    let hash = hash_token(token);
    let fila: Option<(u64,)> = sqlx::query_as(
        "SELECT usuario_id FROM sesiones \
         WHERE hash_token = ? AND ultima_actividad >= UTC_TIMESTAMP(3) - INTERVAL 8 HOUR",
    )
    .bind(&hash)
    .fetch_optional(pool)
    .await?;
    if fila.is_none() {
        sqlx::query("DELETE FROM sesiones WHERE hash_token = ?").bind(&hash).execute(pool).await?;
    }
    Ok(fila.map(|(usuario_id,)| usuario_id))
}

/// Marca la sesión como usada ahora (reinicia el plazo de 8 horas de inactividad).
pub async fn registrar_actividad(pool: &sqlx::MySqlPool, token: &str) -> Result<(), ErrorApi> {
    sqlx::query("UPDATE sesiones SET ultima_actividad = UTC_TIMESTAMP(3) WHERE hash_token = ?")
        .bind(hash_token(token))
        .execute(pool)
        .await?;
    Ok(())
}

/// Cierra una sesión (logout).
pub async fn cerrar(pool: &sqlx::MySqlPool, token: &str) -> Result<(), ErrorApi> {
    sqlx::query("DELETE FROM sesiones WHERE hash_token = ?").bind(hash_token(token)).execute(pool).await?;
    Ok(())
}

/// Cierra todas las sesiones del usuario menos la actual. Se usa al cambiar la contraseña: si alguien más
/// la conocía, su sesión abierta muere con ella. Acepta una transacción para ir junto con el cambio.
pub async fn cerrar_otras<'e, E: sqlx::MySqlExecutor<'e>>(
    ejecutor: E,
    usuario_id: u64,
    token_actual: &str,
) -> Result<(), ErrorApi> {
    sqlx::query("DELETE FROM sesiones WHERE usuario_id = ? AND hash_token <> ?")
        .bind(usuario_id)
        .bind(hash_token(token_actual))
        .execute(ejecutor)
        .await?;
    Ok(())
}

/// Cierra todas las sesiones de un usuario (al desactivarlo). Acepta una transacción para que vaya junto con la desactivación.
pub async fn cerrar_todas<'e, E: sqlx::MySqlExecutor<'e>>(ejecutor: E, usuario_id: u64) -> Result<(), ErrorApi> {
    sqlx::query("DELETE FROM sesiones WHERE usuario_id = ?").bind(usuario_id).execute(ejecutor).await?;
    Ok(())
}

/// Borra las sesiones que llevan más de 8 horas inactivas. Se llama en cada login correcto: sin esto las filas
/// vencidas de quienes nunca volvieron se acumularían para siempre (solo se borran al intentar usarlas).
pub async fn borrar_vencidas(pool: &sqlx::MySqlPool) -> Result<(), ErrorApi> {
    sqlx::query("DELETE FROM sesiones WHERE ultima_actividad < UTC_TIMESTAMP(3) - INTERVAL 8 HOUR")
        .execute(pool)
        .await?;
    Ok(())
}
