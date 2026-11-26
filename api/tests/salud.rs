//! Prueba de integración del endpoint de salud (necesita MariaDB: `#[sqlx::test]` crea una base temporal).

mod comun;

use axum::http::StatusCode;
use sqlx::MySqlPool;

#[sqlx::test]
async fn salud_responde_ok(pool: MySqlPool) {
    let app = comun::app_de_prueba(pool).await;
    let (estado, _, cuerpo) = comun::pedir(&app, "GET", "/api/salud", None, None).await;
    assert_eq!(estado, StatusCode::OK);
    assert_eq!(cuerpo, serde_json::json!({"estado": "ok"}));
}
