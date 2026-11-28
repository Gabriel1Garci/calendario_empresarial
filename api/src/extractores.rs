//! Patrón Extractor propio (adaptador de errores): `CuerpoJson<T>` hace lo mismo que `axum::Json<T>` al leer,
//! pero si el cuerpo es inválido responde con el `ErrorApi` JSON del proyecto en vez del texto plano de axum.
//! `RutaJson<T>` hace lo mismo con los parámetros de la ruta (por ejemplo un `{id}` que no es número).

use axum::extract::{FromRequest, FromRequestParts, Path, Query, Request};
use axum::http::request::Parts;
use axum::Json;
use serde::de::DeserializeOwned;

use crate::error::ErrorApi;

/// Cuerpo JSON ya deserializado; úsese en los handlers en lugar de `Json<T>` para recibir datos.
pub struct CuerpoJson<T>(pub T);

impl<T, S> FromRequest<S> for CuerpoJson<T>
where
    T: DeserializeOwned,
    S: Send + Sync,
{
    type Rejection = ErrorApi;

    /// Delega en `Json<T>` y convierte su rechazo en `ErrorApi::Validacion` (400 `cuerpo_invalido`).
    async fn from_request(peticion: Request, estado: &S) -> Result<Self, ErrorApi> {
        let Json(valor) = Json::<T>::from_request(peticion, estado).await?;
        Ok(CuerpoJson(valor))
    }
}

/// Parámetro de ruta ya convertido; úsese en lugar de `axum::extract::Path<T>`.
pub struct RutaJson<T>(pub T);

impl<T, S> FromRequestParts<S> for RutaJson<T>
where
    T: DeserializeOwned + Send,
    S: Send + Sync,
{
    type Rejection = ErrorApi;

    /// Delega en `Path<T>` y convierte su rechazo en `ErrorApi::Validacion` (400 `ruta_invalida`).
    async fn from_request_parts(partes: &mut Parts, estado: &S) -> Result<Self, ErrorApi> {
        let Path(valor) = Path::<T>::from_request_parts(partes, estado).await?;
        Ok(RutaJson(valor))
    }
}

/// Parámetros de consulta (`?a=1&b=2`) ya convertidos; úsese en lugar de `axum::extract::Query<T>`.
pub struct ConsultaJson<T>(pub T);

impl<T, S> FromRequestParts<S> for ConsultaJson<T>
where
    T: DeserializeOwned,
    S: Send + Sync,
{
    type Rejection = ErrorApi;

    /// Delega en `Query<T>` y convierte su rechazo en `ErrorApi::Validacion` (400 `consulta_invalida`).
    async fn from_request_parts(partes: &mut Parts, estado: &S) -> Result<Self, ErrorApi> {
        let Query(valor) = Query::<T>::from_request_parts(partes, estado).await?;
        Ok(ConsultaJson(valor))
    }
}
