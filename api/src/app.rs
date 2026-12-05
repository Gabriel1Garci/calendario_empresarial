//! Patrón Composición del router: aquí se arma el `Router` de axum con todas las rutas y su estado.

use axum::routing::get;
use axum::{middleware, Json, Router};

use crate::auth::middleware::csrf;
use crate::auditoria::rutas as rutas_auditoria;
use crate::auth::rutas;
use crate::error::ErrorApi;
use crate::estado::EstadoApp;
use crate::calendario::rutas as rutas_calendario;
use crate::catalogos::rutas as rutas_catalogos;
use crate::departamentos::rutas as rutas_departamentos;
use crate::feriados::rutas as rutas_feriados;
use crate::gerencia::rutas as rutas_gerencia;
use crate::horas_extra::rutas as rutas_horas_extra;
use crate::planilla::rutas as rutas_planilla;
use crate::recibos::rutas as rutas_recibos;
use crate::incidencias::rutas as rutas_incidencias;
use crate::saldo::rutas as rutas_saldo;
use crate::solicitudes::rutas as rutas_solicitudes;
use crate::usuarios::rutas as rutas_usuarios;

/// Construye el router de la API con el estado inyectado.
pub fn construir_app(estado: EstadoApp) -> Router {
    Router::new()
        .route("/api/salud", get(salud))
        .merge(rutas::rutas())
        .merge(rutas_usuarios::rutas())
        .merge(rutas_departamentos::rutas())
        .merge(rutas_feriados::rutas())
        .merge(rutas_catalogos::rutas())
        .merge(rutas_solicitudes::rutas())
        .merge(rutas_saldo::rutas())
        .merge(rutas_calendario::rutas())
        .merge(rutas_incidencias::rutas())
        .merge(rutas_horas_extra::rutas())
        .merge(rutas_planilla::rutas())
        .merge(rutas_recibos::rutas())
        .merge(rutas_gerencia::rutas())
        .merge(rutas_auditoria::rutas())
        .fallback(ruta_no_encontrada)
        .method_not_allowed_fallback(metodo_no_permitido)
        .layer(middleware::from_fn(csrf))
        .with_state(estado)
}

/// Responde que la API está viva.
async fn salud() -> Json<serde_json::Value> {
    Json(serde_json::json!({"estado": "ok"}))
}

/// Ruta desconocida: 404 en el formato JSON del proyecto (axum respondería vacío).
async fn ruta_no_encontrada() -> ErrorApi {
    ErrorApi::NoEncontrado
}

/// Método incorrecto en una ruta que existe: 405 en el formato JSON del proyecto.
async fn metodo_no_permitido() -> ErrorApi {
    ErrorApi::MetodoNoPermitido
}
