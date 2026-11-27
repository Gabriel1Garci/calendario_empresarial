//! Patrón Extractor propio (adaptador de errores): `CuerpoJson<T>` hace lo mismo que `axum::Json<T>` al leer,
//! pero si el cuerpo es inválido responde con el `ErrorApi` JSON del proyecto en vez del texto plano de axum.

use axum::extract::FromRequest;
use axum::extract::Request;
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
