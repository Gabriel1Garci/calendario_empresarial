//! Patrón Middleware + Extractor: `csrf` filtra las peticiones antes de llegar a los handlers, y
//! `UsuarioActual` es un extractor que convierte la cookie de sesión en el usuario autenticado.

use axum::extract::{FromRequestParts, Request};
use axum::http::header::COOKIE;
use axum::http::request::Parts;
use axum::http::{HeaderMap, Method};
use axum::middleware::Next;
use axum::response::Response;

use crate::auth::sesion;
use crate::error::ErrorApi;
use crate::estado::EstadoApp;
use crate::roles::Rol;
use crate::usuarios::modelo::Usuario;
use crate::usuarios::repo;

/// Nombre de la cookie de sesión.
pub const NOMBRE_COOKIE: &str = "gl_sesion";

/// Usuario autenticado de la petición, junto con el token de su sesión (para poder cerrarla).
pub struct UsuarioActual {
    pub usuario: Usuario,
    pub token: String,
}

impl FromRequestParts<EstadoApp> for UsuarioActual {
    type Rejection = ErrorApi;

    /// Valida la cookie: sesión existente y vigente, usuario activo y no bloqueado. Si todo está bien,
    /// renueva la última actividad. Cualquier fallo responde 401 sin dar más detalles.
    async fn from_request_parts(parts: &mut Parts, estado: &EstadoApp) -> Result<Self, ErrorApi> {
        let token = token_de_cookie(&parts.headers).ok_or(ErrorApi::NoAutenticado)?;
        let usuario_id = sesion::usuario_de_sesion_vigente(&estado.pool, &token)
            .await?
            .ok_or(ErrorApi::NoAutenticado)?;
        let usuario = repo::buscar_por_id(&estado.pool, usuario_id).await?.ok_or(ErrorApi::NoAutenticado)?;
        if !usuario.activo || usuario.bloqueado {
            return Err(ErrorApi::NoAutenticado);
        }
        exigir_cambio(&usuario, parts.uri.path())?;
        sesion::registrar_actividad(&estado.pool, &token).await?;
        Ok(UsuarioActual { usuario, token })
    }
}

/// Rutas que un usuario con cambio de contraseña pendiente sí puede usar: ver quién es, salir y cambiarla.
const RUTAS_PERMITIDAS_CON_CAMBIO_PENDIENTE: [&str; 3] =
    ["/api/auth/yo", "/api/auth/logout", "/api/auth/cambiar-contrasena"];

/// Mientras `debe_cambiar_contrasena` sea verdadero, solo se permiten las rutas de la lista de arriba; el resto da 403.
/// Vive en el extractor `UsuarioActual` y no en un middleware aparte porque toda ruta protegida ya lo pide:
/// la regla se aplica sola, sin una segunda consulta de sesión, y las rutas públicas (`/api/auth/login`,
/// `/api/salud`) nunca lo piden, así que nunca las alcanza.
fn exigir_cambio(usuario: &Usuario, ruta: &str) -> Result<(), ErrorApi> {
    if usuario.debe_cambiar_contrasena && !RUTAS_PERMITIDAS_CON_CAMBIO_PENDIENTE.contains(&ruta) {
        return Err(ErrorApi::DebeCambiarContrasena);
    }
    Ok(())
}

/// Exige que el usuario tenga uno de los roles permitidos; si no, 403.
pub fn exigir_rol(actual: &UsuarioActual, roles: &[Rol]) -> Result<(), ErrorApi> {
    if roles.contains(&actual.usuario.rol) {
        Ok(())
    } else {
        Err(ErrorApi::Prohibido)
    }
}

/// Protección CSRF: las peticiones que modifican datos en `/api` deben traer `X-Gestio: 1`.
/// Un formulario de otro sitio no puede añadir esa cabecera, así que no puede usar la cookie de la víctima.
pub async fn csrf(peticion: Request, siguiente: Next) -> Result<Response, ErrorApi> {
    let modifica = matches!(*peticion.method(), Method::POST | Method::PUT | Method::PATCH | Method::DELETE);
    let en_api = peticion.uri().path().starts_with("/api");
    let trae_cabecera = peticion.headers().get("X-Gestio").is_some_and(|valor| valor == "1");
    if modifica && en_api && !trae_cabecera {
        return Err(ErrorApi::Csrf);
    }
    Ok(siguiente.run(peticion).await)
}

/// IP del cliente: primer valor de `X-Forwarded-For` (el proxy la pone ahí). `None` si no viene.
pub fn ip_cliente(cabeceras: &HeaderMap) -> Option<String> {
    let valor = cabeceras.get("X-Forwarded-For")?.to_str().ok()?;
    let primera = valor.split(',').next()?.trim();
    if primera.is_empty() {
        None
    } else {
        Some(primera.to_string())
    }
}

/// Busca el valor de la cookie `gl_sesion` en la cabecera `Cookie`.
fn token_de_cookie(cabeceras: &HeaderMap) -> Option<String> {
    let prefijo = format!("{NOMBRE_COOKIE}=");
    cabeceras
        .get_all(COOKIE)
        .iter()
        .filter_map(|valor| valor.to_str().ok())
        .flat_map(|valor| valor.split(';'))
        .find_map(|par| par.trim().strip_prefix(prefijo.as_str()))
        .filter(|token| !token.is_empty())
        .map(str::to_string)
}
