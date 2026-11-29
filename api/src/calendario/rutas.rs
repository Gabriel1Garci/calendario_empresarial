//! Patrón Controlador (controladores delgados): el handler exige el rol permitido, traduce HTTP a una llamada
//! del servicio y devuelve JSON. Aquí no hay reglas de negocio ni SQL.

use axum::extract::State;
use axum::routing::get;
use axum::{Json, Router};

use crate::auth::middleware::{exigir_rol, UsuarioActual};
use crate::calendario::modelo::{Calendario, ConsultaCalendario};
use crate::calendario::servicio;
use crate::error::ErrorApi;
use crate::estado::EstadoApp;
use crate::extractores::ConsultaJson;
use crate::roles::Rol;

/// Roles con calendario; el Admin no participa de las solicitudes.
const ROLES_CON_CALENDARIO: [Rol; 4] = [Rol::Colaborador, Rol::Supervisor, Rol::Rrhh, Rol::Gerencia];

/// Rutas del calendario, listas para unir al router principal.
pub fn rutas() -> Router<EstadoApp> {
    Router::new().route("/api/calendario", get(ver))
}

/// Quién está fuera entre dos fechas, según el alcance del rol de quien consulta.
async fn ver(
    State(estado): State<EstadoApp>,
    actual: UsuarioActual,
    ConsultaJson(consulta): ConsultaJson<ConsultaCalendario>,
) -> Result<Json<Calendario>, ErrorApi> {
    exigir_rol(&actual, &ROLES_CON_CALENDARIO)?;
    Ok(Json(servicio::calendario(&estado, &actual.usuario, consulta).await?))
}
