//! Patrón Error centralizado: un solo tipo `ErrorApi` que se convierte a respuesta HTTP JSON con `IntoResponse`.

use axum::extract::rejection::{JsonRejection, PathRejection, QueryRejection};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;

/// Todos los errores que una ruta puede devolver.
#[derive(Debug, thiserror::Error)]
pub enum ErrorApi {
    #[error("no autenticado")]
    NoAutenticado,
    #[error("credenciales inválidas")]
    CredencialesInvalidas,
    #[error("csrf")]
    Csrf,
    #[error("prohibido")]
    Prohibido,
    #[error("prohibido: {mensaje}")]
    ProhibidoCon { codigo: &'static str, mensaje: String },
    #[error("debe cambiar la contraseña")]
    DebeCambiarContrasena,
    #[error("no encontrado")]
    NoEncontrado,
    #[error("no encontrado: {mensaje}")]
    NoEncontradoCon { codigo: &'static str, mensaje: String },
    #[error("método no permitido")]
    MetodoNoPermitido,
    #[error("conflicto: {mensaje}")]
    Conflicto { codigo: &'static str, mensaje: String },
    #[error("conflicto: {mensaje}")]
    ConflictoConDetalle { codigo: &'static str, mensaje: String, detalle: serde_json::Value },
    #[error("validación: {mensaje}")]
    Validacion { codigo: &'static str, mensaje: String },
    #[error("usuario bloqueado")]
    Bloqueado,
    #[error("demasiados intentos")]
    DemasiadosIntentos,
    #[error("error interno: {0}")]
    Interno(anyhow::Error),
}

impl ErrorApi {
    /// Error 409 de quien aún no tiene departamento.
    pub fn sin_departamento() -> Self {
        ErrorApi::Conflicto {
            codigo: "sin_departamento",
            mensaje: "Primero RRHH debe asignarte a un departamento.".into(),
        }
    }

    /// Devuelve el estado HTTP, el código en snake_case y el mensaje en español de este error.
    fn partes(&self) -> (StatusCode, &'static str, String) {
        match self {
            ErrorApi::NoAutenticado => (StatusCode::UNAUTHORIZED, "no_autenticado", "Debe iniciar sesión.".into()),
            ErrorApi::CredencialesInvalidas => (
                StatusCode::UNAUTHORIZED,
                "credenciales_invalidas",
                "Correo o contraseña incorrectos.".into(),
            ),
            ErrorApi::ProhibidoCon { codigo, mensaje } => (StatusCode::FORBIDDEN, codigo, mensaje.clone()),
            ErrorApi::Csrf => (StatusCode::FORBIDDEN, "csrf", "Petición rechazada por seguridad (falta X-Gestio).".into()),
            ErrorApi::Prohibido => (StatusCode::FORBIDDEN, "prohibido", "No tiene permiso para hacer esto.".into()),
            ErrorApi::DebeCambiarContrasena => (
                StatusCode::FORBIDDEN,
                "debe_cambiar_contrasena",
                "Debes cambiar tu contraseña antes de continuar.".into(),
            ),
            ErrorApi::NoEncontrado => (StatusCode::NOT_FOUND, "no_encontrado", "No se encontró lo que busca.".into()),
            ErrorApi::NoEncontradoCon { codigo, mensaje } => (StatusCode::NOT_FOUND, codigo, mensaje.clone()),
            ErrorApi::MetodoNoPermitido => {
                (StatusCode::METHOD_NOT_ALLOWED, "metodo_no_permitido", "Método no permitido.".into())
            }
            ErrorApi::Conflicto { codigo, mensaje } | ErrorApi::ConflictoConDetalle { codigo, mensaje, .. } => {
                (StatusCode::CONFLICT, codigo, mensaje.clone())
            }
            ErrorApi::Validacion { codigo, mensaje } => (StatusCode::BAD_REQUEST, codigo, mensaje.clone()),
            ErrorApi::Bloqueado => (
                StatusCode::LOCKED,
                "usuario_bloqueado",
                "Tu usuario está bloqueado. Pide a Recursos Humanos o al administrador que lo desbloquee.".into(),
            ),
            ErrorApi::DemasiadosIntentos => (
                StatusCode::TOO_MANY_REQUESTS,
                "demasiados_intentos",
                "Demasiados intentos. Espere un momento e intente de nuevo.".into(),
            ),
            ErrorApi::Interno(_) => (StatusCode::INTERNAL_SERVER_ERROR, "interno", "Ocurrió un error interno.".into()),
        }
    }
}

impl IntoResponse for ErrorApi {
    /// Convierte el error en `{"error": codigo, "mensaje": texto}` (más `"detalle"` si el error lo trae); el detalle de
    /// `Interno` solo va al log.
    fn into_response(self) -> Response {
        if let ErrorApi::Interno(detalle) = &self {
            tracing::error!("error interno: {detalle:?}");
        }
        let (estado, codigo, mensaje) = self.partes();
        let mut cuerpo = serde_json::json!({"error": codigo, "mensaje": mensaje});
        if let ErrorApi::ConflictoConDetalle { detalle, .. } = self {
            cuerpo["detalle"] = detalle;
        }
        (estado, Json(cuerpo)).into_response()
    }
}

impl From<JsonRejection> for ErrorApi {
    /// Cuerpo mal formado, campos faltantes o sin Content-Type: se responde en el formato JSON del proyecto.
    fn from(_: JsonRejection) -> Self {
        ErrorApi::Validacion { codigo: "cuerpo_invalido", mensaje: "El cuerpo de la petición no es válido.".into() }
    }
}

impl From<PathRejection> for ErrorApi {
    /// Parámetro de ruta inválido (por ejemplo un id no numérico): mismo formato JSON del proyecto.
    fn from(_: PathRejection) -> Self {
        ErrorApi::Validacion { codigo: "ruta_invalida", mensaje: "La ruta de la petición no es válida.".into() }
    }
}

impl From<sqlx::Error> for ErrorApi {
    /// Un fallo de base de datos se trata como error interno.
    fn from(error: sqlx::Error) -> Self {
        ErrorApi::Interno(error.into())
    }
}

/// Indica si el error de SQLx es "clave unica repetida" (error 1062 de MariaDB).
pub fn es_clave_duplicada(error: &sqlx::Error) -> bool {
    error
        .as_database_error()
        .and_then(|e| e.try_downcast_ref::<sqlx::mysql::MySqlDatabaseError>())
        .is_some_and(|e| e.number() == 1062)
}

impl From<QueryRejection> for ErrorApi {
    /// Parámetros de consulta inválidos (por ejemplo `?anio=abc`): mismo formato JSON del proyecto.
    fn from(_: QueryRejection) -> Self {
        ErrorApi::Validacion {
            codigo: "consulta_invalida",
            mensaje: "Los parámetros de la consulta no son válidos.".into(),
        }
    }
}
