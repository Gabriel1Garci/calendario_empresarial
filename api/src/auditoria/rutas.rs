//! Patrón Controlador (controladores delgados): el handler exige el rol permitido, traduce HTTP a una llamada
//! del servicio y devuelve JSON. Aquí no hay reglas de negocio ni SQL.

use axum::extract::State;
use axum::routing::get;
use axum::{Json, Router};

use crate::auditoria::modelo::{ConsultaAuditoria, PaginaAuditoria, PersonaConRol};
use crate::auditoria::servicio;
use crate::auth::middleware::{exigir_rol, UsuarioActual};
use crate::error::ErrorApi;
use crate::estado::EstadoApp;
use crate::extractores::ConsultaJson;
use crate::roles::Rol;

/// Roles que consultan la auditoría.
const ROLES_CON_AUDITORIA: [Rol; 2] = [Rol::Rrhh, Rol::Admin];

/// Rutas de consulta de auditoría, listas para unir al router principal.
pub fn rutas() -> Router<EstadoApp> {
    Router::new().route("/api/auditoria", get(consultar)).route("/api/auditoria/personas", get(listar_personas))
}

/// Lista paginada de eventos de auditoría con filtros.
async fn consultar(
    State(estado): State<EstadoApp>,
    actual: UsuarioActual,
    ConsultaJson(consulta): ConsultaJson<ConsultaAuditoria>,
) -> Result<Json<PaginaAuditoria>, ErrorApi> {
    exigir_rol(&actual, &ROLES_CON_AUDITORIA)?;
    Ok(Json(servicio::consultar(&estado, actual.usuario.rol, consulta).await?))
}

/// Personas para el filtro "Persona" de la consulta.
async fn listar_personas(State(estado): State<EstadoApp>, actual: UsuarioActual) -> Result<Json<Vec<PersonaConRol>>, ErrorApi> {
    exigir_rol(&actual, &ROLES_CON_AUDITORIA)?;
    Ok(Json(servicio::personas(&estado, actual.usuario.rol).await?))
}
