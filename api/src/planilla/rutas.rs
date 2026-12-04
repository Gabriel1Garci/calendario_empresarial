//! Patrón Controlador (controladores delgados): cada handler exige el rol RRHH, traduce HTTP a una llamada del
//! servicio y devuelve el resultado como JSON. Aquí no hay reglas de negocio ni SQL.

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{get, post, put};
use axum::{Json, Router};

use super::cierre;
use super::modelo::{
    CambiosBono, ConsultaPlanillas, DatosBono, PlanillaDetalle, PlanillaResumen, Recibo, SolicitudDecimo,
    SolicitudQuincena,
};
use super::{decimo_servicio, servicio};
use crate::auth::middleware::{UsuarioActual, exigir_rol, ip_cliente};
use crate::error::ErrorApi;
use crate::estado::EstadoApp;
use crate::extractores::{ConsultaJson, CuerpoJson, RutaJson};
use crate::roles::Rol;

/// Rutas de la planilla, listas para unir al router principal.
pub fn rutas() -> Router<EstadoApp> {
    Router::new()
        .route("/api/planillas", get(listar))
        .route("/api/planillas/quincenas", post(generar_quincena))
        .route("/api/planillas/decimo", post(generar_decimo))
        .route("/api/planillas/{id}", get(detalle))
        .route("/api/planillas/{id}/recalcular", post(recalcular))
        .route("/api/planillas/{id}/recibos/{persona_id}", get(recibo))
        .route("/api/planillas/{id}/bonos", post(crear_bono))
        .route("/api/planillas/{id}/bonos/{bono_id}", put(editar_bono).delete(quitar_bono))
        .route("/api/planillas/{id}/cerrar", post(cerrar))
}

/// Agrega un bono a una persona del borrador; responde 201 con su recibo.
async fn crear_bono(
    State(estado): State<EstadoApp>,
    cabeceras: HeaderMap,
    actual: UsuarioActual,
    RutaJson(id): RutaJson<u64>,
    CuerpoJson(datos): CuerpoJson<DatosBono>,
) -> Result<(StatusCode, Json<Recibo>), ErrorApi> {
    exigir_rol(&actual, &[Rol::Rrhh])?;
    let recibo = cierre::crear_bono(&estado, &actual.usuario, ip_cliente(&cabeceras), id, datos).await?;
    Ok((StatusCode::CREATED, Json(recibo)))
}

/// Cambia un bono del borrador; responde con el recibo de la persona.
async fn editar_bono(
    State(estado): State<EstadoApp>,
    cabeceras: HeaderMap,
    actual: UsuarioActual,
    RutaJson((id, bono_id)): RutaJson<(u64, u64)>,
    CuerpoJson(cambios): CuerpoJson<CambiosBono>,
) -> Result<Json<Recibo>, ErrorApi> {
    exigir_rol(&actual, &[Rol::Rrhh])?;
    Ok(Json(cierre::editar_bono(&estado, &actual.usuario, ip_cliente(&cabeceras), id, bono_id, cambios).await?))
}

/// Quita un bono del borrador; responde con el recibo de la persona.
async fn quitar_bono(
    State(estado): State<EstadoApp>,
    cabeceras: HeaderMap,
    actual: UsuarioActual,
    RutaJson((id, bono_id)): RutaJson<(u64, u64)>,
) -> Result<Json<Recibo>, ErrorApi> {
    exigir_rol(&actual, &[Rol::Rrhh])?;
    Ok(Json(cierre::quitar_bono(&estado, &actual.usuario, ip_cliente(&cabeceras), id, bono_id).await?))
}

/// Cierra la planilla: desde ahí no cambia.
async fn cerrar(
    State(estado): State<EstadoApp>,
    cabeceras: HeaderMap,
    actual: UsuarioActual,
    RutaJson(id): RutaJson<u64>,
) -> Result<Json<PlanillaDetalle>, ErrorApi> {
    exigir_rol(&actual, &[Rol::Rrhh])?;
    Ok(Json(cierre::cerrar(&estado, &actual.usuario, ip_cliente(&cabeceras), id).await?))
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

/// Genera el borrador de una partida del XIII mes; responde 201.
async fn generar_decimo(
    State(estado): State<EstadoApp>,
    cabeceras: HeaderMap,
    actual: UsuarioActual,
    CuerpoJson(solicitud): CuerpoJson<SolicitudDecimo>,
) -> Result<(StatusCode, Json<PlanillaDetalle>), ErrorApi> {
    exigir_rol(&actual, &[Rol::Rrhh])?;
    let detalle = decimo_servicio::generar(&estado, &actual.usuario, ip_cliente(&cabeceras), solicitud).await?;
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
