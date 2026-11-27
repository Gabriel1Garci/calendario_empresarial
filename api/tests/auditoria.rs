//! Pruebas de la auditoría: se guarda el evento y la tabla es inmutable (triggers).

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
    let (accion, ip): (String, String) = sqlx::query_as("SELECT accion, ip FROM auditoria")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!((accion.as_str(), ip.as_str()), ("prueba", "10.0.0.1"));
}

#[sqlx::test(migrations = "./migrations")]
async fn la_auditoria_no_se_puede_modificar_ni_borrar(pool: MySqlPool) {
    registrar_evento_de_prueba(&pool).await;
    assert!(sqlx::query("UPDATE auditoria SET accion = 'x'").execute(&pool).await.is_err());
    assert!(sqlx::query("DELETE FROM auditoria").execute(&pool).await.is_err());
}
