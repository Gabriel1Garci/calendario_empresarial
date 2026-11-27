//! Pruebas de la auditoría: se guarda el evento y la tabla es inmutable (triggers).
//! Patrón: pruebas de integración contra MariaDB real con `#[sqlx::test]` (una base temporal por prueba).

use gestio_api::auditoria::{self, EventoAuditoria};
use serde_json::json;
use sqlx::MySqlPool;

/// Registra el evento de prueba que usan las dos pruebas.
async fn registrar_evento_de_prueba(pool: &MySqlPool) {
    auditoria::registrar(
        pool,
        EventoAuditoria {
            usuario_id: None,
            en_nombre_de: None,
            accion: "prueba",
            entidad: "usuario",
            entidad_id: Some("7".into()),
            valor_anterior: None,
            valor_nuevo: Some(json!({"a": 1})),
            ip: Some("10.0.0.1".into()),
        },
    )
    .await
    .unwrap();
}

#[sqlx::test(migrations = "./migrations")]
async fn registrar_guarda_el_evento(pool: MySqlPool) {
    registrar_evento_de_prueba(&pool).await;
    let (accion, ip, valor_nuevo, en_nombre_de): (String, String, serde_json::Value, Option<u64>) =
        sqlx::query_as("SELECT accion, ip, valor_nuevo, en_nombre_de FROM auditoria")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!((accion.as_str(), ip.as_str()), ("prueba", "10.0.0.1"));
    assert_eq!(valor_nuevo, json!({"a": 1}));
    assert_eq!(en_nombre_de, None);
}

#[sqlx::test(migrations = "./migrations")]
async fn la_auditoria_no_se_puede_modificar_ni_borrar(pool: MySqlPool) {
    registrar_evento_de_prueba(&pool).await;
    let mensaje_esperado = "La auditoría no se puede modificar";
    let error_update = sqlx::query("UPDATE auditoria SET accion = 'x'").execute(&pool).await.unwrap_err();
    assert!(error_update.to_string().contains(mensaje_esperado), "{error_update}");
    let error_delete = sqlx::query("DELETE FROM auditoria").execute(&pool).await.unwrap_err();
    assert!(error_delete.to_string().contains(mensaje_esperado), "{error_delete}");
    let (cantidad,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM auditoria").fetch_one(&pool).await.unwrap();
    assert_eq!(cantidad, 1);
}
