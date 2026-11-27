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

#[sqlx::test]
async fn ruta_desconocida_da_404_en_json(pool: MySqlPool) {
    let app = comun::app_de_prueba(pool).await;
    let (estado, _, cuerpo) = comun::pedir(&app, "GET", "/api/no-existe", None, None).await;
    assert_eq!(estado, StatusCode::NOT_FOUND);
    assert_eq!(cuerpo["error"], "no_encontrado");
}

#[sqlx::test]
async fn metodo_incorrecto_da_405_en_json(pool: MySqlPool) {
    let app = comun::app_de_prueba(pool).await;
    let (estado, _, cuerpo) = comun::pedir(&app, "POST", "/api/salud", None, None).await;
    assert_eq!(estado, StatusCode::METHOD_NOT_ALLOWED);
    assert_eq!(cuerpo["error"], "metodo_no_permitido");
    assert_eq!(cuerpo["mensaje"], "Método no permitido.");
}
