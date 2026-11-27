//! Patrón Repository (registro de eventos append-only): único punto que escribe en la tabla `auditoria`,
//! que solo admite inserciones porque la base de datos bloquea UPDATE y DELETE con triggers.

use crate::error::ErrorApi;

/// Datos de un evento a auditar. `usuario_id` en `None` significa sistema o login fallido de un correo inexistente.
pub struct EventoAuditoria<'a> {
    pub usuario_id: Option<u64>,
    pub en_nombre_de: Option<u64>,
    pub accion: &'a str,
    pub entidad: &'a str,
    pub entidad_id: Option<String>,
    pub valor_anterior: Option<serde_json::Value>,
    pub valor_nuevo: Option<serde_json::Value>,
    pub ip: Option<String>,
}

/// Guarda el evento. Acepta el pool o una transacción, para que la acción y su auditoría se guarden juntas.
pub async fn registrar<'e, E: sqlx::MySqlExecutor<'e>>(
    ejecutor: E,
    evento: EventoAuditoria<'_>,
) -> Result<(), ErrorApi> {
    sqlx::query(
        "INSERT INTO auditoria \
         (usuario_id, en_nombre_de, accion, entidad, entidad_id, valor_anterior, valor_nuevo, ip, creado_en) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, UTC_TIMESTAMP(3))",
    )
    .bind(evento.usuario_id)
    .bind(evento.en_nombre_de)
    .bind(evento.accion)
    .bind(evento.entidad)
    .bind(evento.entidad_id)
    .bind(evento.valor_anterior)
    .bind(evento.valor_nuevo)
    .bind(evento.ip)
    .execute(ejecutor)
    .await?;
    Ok(())
}
