//! Patrón Controlador (controladores delgados): cada handler traduce HTTP a una llamada del servicio y de vuelta a HTTP.
//! La cookie de sesión se arma aquí porque es un detalle del protocolo web.

use axum::extract::State;
use axum::http::header::SET_COOKIE;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{AppendHeaders, IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;

use crate::auth::middleware::{ip_cliente, UsuarioActual, NOMBRE_COOKIE};
use crate::auth::servicio;
use crate::error::ErrorApi;
use crate::estado::EstadoApp;
use crate::extractores::CuerpoJson;
use crate::usuarios::modelo::UsuarioPublico;

/// Rutas de autenticación, listas para unir al router principal.
pub fn rutas() -> Router<EstadoApp> {
    Router::new()
        .route("/api/auth/login", post(login))
        .route("/api/auth/logout", post(logout))
        .route("/api/auth/yo", get(yo))
        .route("/api/auth/cambiar-contrasena", post(cambiar_contrasena))
}

/// Cuerpo de `POST /api/auth/login`.
#[derive(Deserialize)]
struct SolicitudLogin {
    correo: String,
    contrasena: String,
}

/// Inicia sesión: responde con el usuario público y la cookie de sesión.
async fn login(
    State(estado): State<EstadoApp>,
    cabeceras: HeaderMap,
    CuerpoJson(solicitud): CuerpoJson<SolicitudLogin>,
) -> Result<Response, ErrorApi> {
    let ip = ip_cliente(&cabeceras);
    let (usuario, token) = servicio::iniciar_sesion(&estado, ip, &solicitud.correo, &solicitud.contrasena).await?;
    let cookie = cookie_de_sesion(&token, estado.cookie_segura);
    Ok((AppendHeaders([(SET_COOKIE, cookie)]), Json(UsuarioPublico::from(usuario))).into_response())
}

/// Cierra la sesión actual y vence la cookie en el navegador.
async fn logout(
    State(estado): State<EstadoApp>,
    cabeceras: HeaderMap,
    actual: UsuarioActual,
) -> Result<Response, ErrorApi> {
    servicio::cerrar_sesion(&estado, actual.usuario.id, &actual.token, ip_cliente(&cabeceras)).await?;
    let cookie = cookie_vencida(estado.cookie_segura);
    Ok((StatusCode::NO_CONTENT, AppendHeaders([(SET_COOKIE, cookie)])).into_response())
}

/// Devuelve quién es el usuario de la sesión actual.
async fn yo(actual: UsuarioActual) -> Json<UsuarioPublico> {
    Json(UsuarioPublico::from(actual.usuario))
}

/// Cuerpo de `POST /api/auth/cambiar-contrasena`.
#[derive(Deserialize)]
struct SolicitudCambioContrasena {
    actual: String,
    nueva: String,
}

/// Cambia la contraseña del usuario de la sesión y responde 204.
async fn cambiar_contrasena(
    State(estado): State<EstadoApp>,
    cabeceras: HeaderMap,
    actual: UsuarioActual,
    CuerpoJson(solicitud): CuerpoJson<SolicitudCambioContrasena>,
) -> Result<StatusCode, ErrorApi> {
    servicio::cambiar_contrasena(&estado, &actual, ip_cliente(&cabeceras), &solicitud.actual, &solicitud.nueva).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Cookie de sesión: HttpOnly (el JavaScript no la lee) y SameSite=Strict (no viaja desde otros sitios).
/// Sin Max-Age: dura mientras el navegador esté abierto; el servidor vence la sesión por inactividad.
fn cookie_de_sesion(token: &str, segura: bool) -> String {
    format!("{NOMBRE_COOKIE}={token}; HttpOnly; SameSite=Strict; Path=/{}", sufijo_secure(segura))
}

/// Misma cookie con valor vacío y `Max-Age=0`, que le dice al navegador que la borre.
fn cookie_vencida(segura: bool) -> String {
    format!("{NOMBRE_COOKIE}=; HttpOnly; SameSite=Strict; Path=/; Max-Age=0{}", sufijo_secure(segura))
}

/// `Secure` solo se agrega cuando se sirve por https.
fn sufijo_secure(segura: bool) -> &'static str {
    if segura {
        "; Secure"
    } else {
        ""
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Con `cookie_segura = true` la cookie lleva `Secure` (solo viaja por https); sin ella, no.
    #[test]
    fn la_cookie_lleva_secure_solo_si_se_pide() {
        assert!(cookie_de_sesion("abc", true).ends_with("; Secure"));
        assert!(!cookie_de_sesion("abc", false).contains("Secure"));
        assert!(cookie_vencida(true).contains("; Secure"));
        assert!(!cookie_vencida(false).contains("Secure"));
    }
}
