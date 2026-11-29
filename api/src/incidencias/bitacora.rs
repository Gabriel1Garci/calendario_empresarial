//! Patrón Bitácora (registro de auditoría): único punto por el que las incidencias escriben en la auditoría.
//! Si RRHH registra por otra persona, `en_nombre_de` guarda a esa persona.

use serde_json::Value;

use crate::auditoria::{self, EventoAuditoria};
use crate::error::ErrorApi;

/// Quién hace el cambio, por quién (si es en nombre de otra persona) y desde qué IP.
pub struct Autor {
    pub actor_id: u64,
    pub en_nombre_de: Option<u64>,
    pub ip: Option<String>,
}

/// Registra un evento de auditoría sobre una incidencia, dentro de la transacción.
pub async fn auditar(
    conexion: &mut sqlx::MySqlConnection,
    autor: &Autor,
    accion: &str,
    incidencia_id: u64,
    valor_anterior: Option<Value>,
    valor_nuevo: Value,
) -> Result<(), ErrorApi> {
    auditoria::registrar(
        conexion,
        EventoAuditoria {
            usuario_id: Some(autor.actor_id),
            en_nombre_de: autor.en_nombre_de,
            accion,
            entidad: "incidencia",
            entidad_id: Some(incidencia_id.to_string()),
            valor_anterior,
            valor_nuevo: Some(valor_nuevo),
            ip: autor.ip.clone(),
        },
    )
    .await
}
