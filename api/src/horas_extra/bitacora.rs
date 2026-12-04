//! Patrón Bitácora (registro de auditoría): único punto por el que las horas extra escriben en la auditoría.

use serde_json::Value;

use crate::auditoria::{self, EventoAuditoria};
use crate::error::ErrorApi;

/// Registra un evento de auditoría sobre un registro de horas extra, dentro de la transacción.
pub async fn auditar(
    conexion: &mut sqlx::MySqlConnection,
    actor_id: u64,
    ip: Option<String>,
    accion: &str,
    horas_extra_id: u64,
    valor_anterior: Option<Value>,
    valor_nuevo: Value,
) -> Result<(), ErrorApi> {
    auditoria::registrar(
        conexion,
        EventoAuditoria {
            usuario_id: Some(actor_id),
            en_nombre_de: None,
            accion,
            entidad: "horas_extra",
            entidad_id: Some(horas_extra_id.to_string()),
            valor_anterior,
            valor_nuevo: Some(valor_nuevo),
            ip,
        },
    )
    .await
}
