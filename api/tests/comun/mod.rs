//! Patrón Fábrica de pruebas: arma la app real sobre una base temporal y ofrece `pedir` para llamarla sin red.

use axum::body::Body;
use axum::http::{HeaderMap, Request, StatusCode};
use axum::Router;
use gestio_api::app::construir_app;
use gestio_api::estado::EstadoApp;
use http_body_util::BodyExt;
use sqlx::MySqlPool;
use tower::ServiceExt;

/// Construye la app con un pool de prueba (cookies sin `Secure`, porque las pruebas no usan https).
pub async fn app_de_prueba(pool: MySqlPool) -> Router {
    construir_app(EstadoApp { pool, cookie_segura: false })
}

/// Hace una petición desde la IP de prueba por defecto (10.0.0.1).
pub async fn pedir(
    app: &Router,
    metodo: &str,
    ruta: &str,
    cookie: Option<&str>,
    cuerpo: Option<serde_json::Value>,
) -> (StatusCode, HeaderMap, serde_json::Value) {
    pedir_desde(app, "10.0.0.1", metodo, ruta, cookie, cuerpo).await
}

/// Hace una petición eligiendo la IP de origen (cabecera `X-Forwarded-For`).
pub async fn pedir_desde(
    app: &Router,
    ip: &str,
    metodo: &str,
    ruta: &str,
    cookie: Option<&str>,
    cuerpo: Option<serde_json::Value>,
) -> (StatusCode, HeaderMap, serde_json::Value) {
    let mut peticion = Request::builder()
        .method(metodo)
        .uri(ruta)
        .header("X-Forwarded-For", ip);
    if metodo != "GET" && metodo != "HEAD" && metodo != "OPTIONS" {
        peticion = peticion.header("X-Gestio", "1");
    }
    if let Some(cookie) = cookie {
        peticion = peticion.header("Cookie", cookie);
    }
    let cuerpo_http = match cuerpo {
        Some(json) => {
            peticion = peticion.header("Content-Type", "application/json");
            Body::from(json.to_string())
        }
        None => Body::empty(),
    };
    let respuesta = app
        .clone()
        .oneshot(peticion.body(cuerpo_http).expect("petición de prueba válida"))
        .await
        .expect("el router no falla");
    let estado = respuesta.status();
    let cabeceras = respuesta.headers().clone();
    let bytes = respuesta.into_body().collect().await.expect("cuerpo legible").to_bytes();
    let json = if bytes.is_empty() {
        serde_json::Value::Null
    } else {
        serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null)
    };
    (estado, cabeceras, json)
}
