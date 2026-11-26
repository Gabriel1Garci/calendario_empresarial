//! Patrón Composición del router: aquí se arma el `Router` de axum con todas las rutas y su estado.

use axum::routing::get;
use axum::{Json, Router};

use crate::estado::EstadoApp;

/// Construye el router de la API con el estado inyectado.
pub fn construir_app(estado: EstadoApp) -> Router {
    Router::new().route("/api/salud", get(salud)).with_state(estado)
}

/// Responde que la API está viva.
async fn salud() -> Json<serde_json::Value> {
    Json(serde_json::json!({"estado": "ok"}))
}
