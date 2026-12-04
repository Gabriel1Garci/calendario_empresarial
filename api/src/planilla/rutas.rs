//! Patrón Controlador (controladores delgados): cada handler exige el rol RRHH, traduce HTTP a una llamada del
//! servicio y devuelve el resultado como JSON. Aquí no hay reglas de negocio ni SQL.

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{get, post};
use axum::{Json, Router};

use super::modelo::{ConsultaPlanillas, PlanillaDetalle, PlanillaResumen, Recibo, SolicitudQuincena};
use super::servicio;
use crate::auth::middleware::{exigir_rol, ip_cliente, UsuarioActual};
use crate::error::ErrorApi;
use crate::estado::EstadoApp;
use crate::extractores::{ConsultaJson, CuerpoJson, RutaJson};
use crate::roles::Rol;

/// Rutas de la planilla, listas para unir al router principal.
pub fn rutas() -> Router<EstadoApp> {
    Router::new()
        .route("/api/planillas", get(listar))
        .route("/api/planillas/quincenas", post(generar_quincena))
        .route("/api/planillas/{id}", get(detalle))
        .route("/api/planillas/{id}/recalcular", post(recalcular))
        .route("/api/planillas/{id}/recibos/{persona_id}", get(recibo))
}

/// Genera el borrador de una quincena; responde 201.
async fn generar_quincena(
    State(estado): State<EstadoApp>,
    cabeceras: HeaderMap,
    actual: UsuarioActual,
    CuerpoJson(solicitud): CuerpoJson<SolicitudQuincena>,
) -> Result<(StatusCode, Json<PlanillaDetalle>), ErrorApi> {
    exigir_rol(&actual, &[Rol::Rrhh])?;
    let detalle = servicio::generar(&estado, &actual.usuario, ip_cliente(&cabeceras), solicitud).await?;
    Ok((StatusCode::CREATED, Json(detalle)))
}

/// Recalcula el borrador conservando los bonos.
async fn recalcular(
    State(estado): State<EstadoApp>,
    cabeceras: HeaderMap,
    actual: UsuarioActual,
    RutaJson(id): RutaJson<u64>,
) -> Result<Json<PlanillaDetalle>, ErrorApi> {
    exigir_rol(&actual, &[Rol::Rrhh])?;
    Ok(Json(servicio::recalcular(&estado, &actual.usuario, ip_cliente(&cabeceras), id).await?))
}

/// Lista de planillas, las más recientes primero.
async fn listar(
    State(estado): State<EstadoApp>,
    actual: UsuarioActual,
    ConsultaJson(consulta): ConsultaJson<ConsultaPlanillas>,
) -> Result<Json<Vec<PlanillaResumen>>, ErrorApi> {
    exigir_rol(&actual, &[Rol::Rrhh])?;
    Ok(Json(servicio::listar(&estado, consulta).await?))
}

/// Detalle de una planilla.
async fn detalle(
    State(estado): State<EstadoApp>,
    actual: UsuarioActual,
    RutaJson(id): RutaJson<u64>,
) -> Result<Json<PlanillaDetalle>, ErrorApi> {
    exigir_rol(&actual, &[Rol::Rrhh])?;
    Ok(Json(servicio::detalle(&estado, id).await?))
}

/// Recibo de una persona en una planilla.
async fn recibo(
    State(estado): State<EstadoApp>,
    actual: UsuarioActual,
    RutaJson((id, persona_id)): RutaJson<(u64, u64)>,
) -> Result<Json<Recibo>, ErrorApi> {
    exigir_rol(&actual, &[Rol::Rrhh])?;
    Ok(Json(servicio::recibo(&estado, id, persona_id).await?))
}
