//! Patrón Controlador (controladores delgados): exige un rol con recibos (colaborador, supervisor o RRHH; Gerencia y
//! Admin no cobran planilla) y delega en el servicio. Aquí no hay reglas de negocio ni SQL.

use axum::extract::State;
use axum::routing::get;
use axum::{Json, Router};

use super::servicio;
use crate::auth::middleware::{UsuarioActual, exigir_rol};
use crate::error::ErrorApi;
use crate::estado::EstadoApp;
use crate::extractores::RutaJson;
use crate::planilla::modelo::{Recibo, ReciboDeLista};
use crate::roles::Rol;

/// Roles que reciben planilla.
const ROLES_CON_RECIBOS: [Rol; 3] = [Rol::Colaborador, Rol::Supervisor, Rol::Rrhh];

/// Rutas de Mis recibos, listas para unir al router principal.
pub fn rutas() -> Router<EstadoApp> {
    Router::new().route("/api/recibos/mios", get(mios)).route("/api/recibos/{id}", get(uno))
}

/// Lista de mis recibos cerrados.
async fn mios(State(estado): State<EstadoApp>, actual: UsuarioActual) -> Result<Json<Vec<ReciboDeLista>>, ErrorApi> {
    exigir_rol(&actual, &ROLES_CON_RECIBOS)?;
    Ok(Json(servicio::mios(&estado, &actual.usuario).await?))
}

/// Un recibo mío.
async fn uno(
    State(estado): State<EstadoApp>,
    actual: UsuarioActual,
    RutaJson(id): RutaJson<u64>,
) -> Result<Json<Recibo>, ErrorApi> {
    exigir_rol(&actual, &ROLES_CON_RECIBOS)?;
    Ok(Json(servicio::uno(&estado, &actual.usuario, id).await?))
}
