//! Patrón Controlador (controladores delgados): el handler exige el rol permitido, traduce HTTP a una llamada
//! del servicio y devuelve JSON. Aquí no hay reglas de negocio ni SQL.

use axum::extract::State;
use axum::routing::get;
use axum::{Json, Router};

use crate::auth::middleware::{exigir_rol, UsuarioActual};
use crate::error::ErrorApi;
use crate::estado::EstadoApp;
use crate::extractores::ConsultaJson;
use crate::gerencia::modelo::{ConsultaPanel, PanelGerencia};
use crate::gerencia::servicio;
use crate::roles::Rol;

/// Roles que ven el panel de Gerencia.
const ROLES_CON_PANEL: [Rol; 2] = [Rol::Gerencia, Rol::Rrhh];

/// Rutas del panel, listas para unir al router principal.
pub fn rutas() -> Router<EstadoApp> {
    Router::new().route("/api/gerencia/panel", get(ver_panel))
}

/// Panel de Gerencia: quién está fuera hoy, ranking, horas extra, saldos y solicitudes pendientes.
async fn ver_panel(
    State(estado): State<EstadoApp>,
    actual: UsuarioActual,
    ConsultaJson(consulta): ConsultaJson<ConsultaPanel>,
) -> Result<Json<PanelGerencia>, ErrorApi> {
    exigir_rol(&actual, &ROLES_CON_PANEL)?;
    Ok(Json(servicio::panel(&estado, &actual.usuario, consulta).await?))
}
