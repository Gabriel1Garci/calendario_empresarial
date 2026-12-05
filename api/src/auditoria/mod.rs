//! Patrón Repository (registro de eventos append-only): único punto que escribe en la tabla `auditoria`,
//! que solo admite inserciones porque la base de datos bloquea UPDATE y DELETE con triggers.

use serde_json::{Map, Value};

pub mod catalogo;
pub mod modelo;
pub mod repo;
pub mod rutas;
pub mod servicio;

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

/// Compara dos JSON objeto y devuelve (valores anteriores, valores nuevos) solo de las claves que difieren.
pub fn diferencias(anterior: &Value, nuevo: &Value) -> (Map<String, Value>, Map<String, Value>) {
    let (mut antes, mut despues) = (Map::new(), Map::new());
    if let (Some(viejo), Some(actual)) = (anterior.as_object(), nuevo.as_object()) {
        for (clave, valor_nuevo) in actual {
            let valor_viejo = viejo.get(clave).unwrap_or(&Value::Null);
            if valor_viejo != valor_nuevo {
                antes.insert(clave.clone(), valor_viejo.clone());
                despues.insert(clave.clone(), valor_nuevo.clone());
            }
        }
    }
    (antes, despues)
}

/// Audita solo los campos que cambiaron entre `antes` y `despues` (un único evento); si no cambió nada, no registra nada.
#[allow(clippy::too_many_arguments)]
pub async fn registrar_cambios(
    conexion: &mut sqlx::MySqlConnection,
    actor_id: u64,
    ip: Option<String>,
    accion: &str,
    entidad: &str,
    entidad_id: String,
    antes: &Value,
    despues: &Value,
) -> Result<(), ErrorApi> {
    let (valores_antes, valores_despues) = diferencias(antes, despues);
    if valores_antes.is_empty() {
        return Ok(());
    }
    registrar(
        conexion,
        EventoAuditoria {
            usuario_id: Some(actor_id),
            en_nombre_de: None,
            accion,
            entidad,
            entidad_id: Some(entidad_id),
            valor_anterior: Some(Value::Object(valores_antes)),
            valor_nuevo: Some(Value::Object(valores_despues)),
            ip,
        },
    )
    .await
}

/// Audita la creación de una entidad: `valor_nuevo` es la fila creada.
pub async fn registrar_creacion(
    conexion: &mut sqlx::MySqlConnection,
    actor_id: u64,
    ip: Option<String>,
    accion: &str,
    entidad: &str,
    entidad_id: String,
    creado: Value,
) -> Result<(), ErrorApi> {
    registrar(
        conexion,
        EventoAuditoria {
            usuario_id: Some(actor_id),
            en_nombre_de: None,
            accion,
            entidad,
            entidad_id: Some(entidad_id),
            valor_anterior: None,
            valor_nuevo: Some(creado),
            ip,
        },
    )
    .await
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use serde_json::json;

    #[test]
    fn diferencias_conserva_solo_las_claves_cambiadas() {
        let (antes, despues) = diferencias(&json!({"a": 1, "b": 2}), &json!({"a": 1, "b": 3}));
        assert_eq!(Value::Object(antes), json!({"b": 2}));
        assert_eq!(Value::Object(despues), json!({"b": 3}));
    }
}
