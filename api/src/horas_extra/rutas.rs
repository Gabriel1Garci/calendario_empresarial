//! Patrón Controlador (controladores delgados): cada handler exige el rol permitido, traduce HTTP a una llamada
//! del servicio y devuelve el resultado como JSON. Aquí no hay reglas de negocio ni SQL.

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{get, post};
use axum::{Json, Router};

use crate::auth::middleware::{exigir_rol, ip_cliente, UsuarioActual};
use crate::error::ErrorApi;
use crate::estado::EstadoApp;
use crate::extractores::{CuerpoJson, RutaJson};
use crate::horas_extra::modelo::{HorasExtra, NuevasHorasExtra, Rechazo};
use crate::horas_extra::{aprobaciones, servicio};
use crate::roles::Rol;

/// Roles que registran horas extra (RRHH, Gerencia y Admin no).
const ROLES_QUE_REGISTRAN: [Rol; 2] = [Rol::Colaborador, Rol::Supervisor];

/// Roles que consultan los registros propios (RRHH solo por si antes tuvo otro rol).
const ROLES_QUE_CONSULTAN: [Rol; 3] = [Rol::Colaborador, Rol::Supervisor, Rol::Rrhh];

/// Rutas de horas extra, listas para unir al router principal.
pub fn rutas() -> Router<EstadoApp> {
    Router::new()
        .route("/api/horas-extra", post(registrar))
        .route("/api/horas-extra/mias", get(mias))
        .route("/api/horas-extra/bandeja-supervisor", get(bandeja_supervisor))
        .route("/api/horas-extra/bandeja-rrhh", get(bandeja_rrhh))
        .route("/api/horas-extra/{id}/aprobar-supervisor", post(aprobar_supervisor))
        .route("/api/horas-extra/{id}/confirmar", post(confirmar))
        .route("/api/horas-extra/{id}/rechazar", post(rechazar))
}

/// Registra horas extra; responde 201.
async fn registrar(
    State(estado): State<EstadoApp>,
    cabeceras: HeaderMap,
    actual: UsuarioActual,
    CuerpoJson(nueva): CuerpoJson<NuevasHorasExtra>,
) -> Result<(StatusCode, Json<HorasExtra>), ErrorApi> {
    exigir_rol(&actual, &ROLES_QUE_REGISTRAN)?;
    let creada = servicio::registrar(&estado, &actual.usuario, ip_cliente(&cabeceras), nueva).await?;
    Ok((StatusCode::CREATED, Json(creada)))
}

/// Registros de la persona, los más recientes primero.
async fn mias(State(estado): State<EstadoApp>, actual: UsuarioActual) -> Result<Json<Vec<HorasExtra>>, ErrorApi> {
    exigir_rol(&actual, &ROLES_QUE_CONSULTAN)?;
    Ok(Json(servicio::mias(&estado, &actual.usuario).await?))
}

/// Bandeja del supervisor.
async fn bandeja_supervisor(
    State(estado): State<EstadoApp>,
    actual: UsuarioActual,
) -> Result<Json<Vec<HorasExtra>>, ErrorApi> {
    exigir_rol(&actual, &[Rol::Supervisor])?;
    Ok(Json(servicio::bandeja_supervisor(&estado, &actual.usuario).await?))
}

/// Bandeja de RRHH.
async fn bandeja_rrhh(State(estado): State<EstadoApp>, actual: UsuarioActual) -> Result<Json<Vec<HorasExtra>>, ErrorApi> {
    exigir_rol(&actual, &[Rol::Rrhh])?;
    Ok(Json(servicio::bandeja_rrhh(&estado).await?))
}

/// El supervisor aprueba su nivel.
async fn aprobar_supervisor(
    State(estado): State<EstadoApp>,
    cabeceras: HeaderMap,
    actual: UsuarioActual,
    RutaJson(id): RutaJson<u64>,
) -> Result<Json<HorasExtra>, ErrorApi> {
    exigir_rol(&actual, &[Rol::Supervisor])?;
    Ok(Json(aprobaciones::aprobar_supervisor(&estado, &actual.usuario, ip_cliente(&cabeceras), id).await?))
}

/// RRHH confirma y congela el desglose.
async fn confirmar(
    State(estado): State<EstadoApp>,
    cabeceras: HeaderMap,
    actual: UsuarioActual,
    RutaJson(id): RutaJson<u64>,
) -> Result<Json<HorasExtra>, ErrorApi> {
    exigir_rol(&actual, &[Rol::Rrhh])?;
    Ok(Json(aprobaciones::confirmar(&estado, &actual.usuario, ip_cliente(&cabeceras), id).await?))
}

/// El supervisor o RRHH rechaza con motivo.
async fn rechazar(
    State(estado): State<EstadoApp>,
    cabeceras: HeaderMap,
    actual: UsuarioActual,
    RutaJson(id): RutaJson<u64>,
    CuerpoJson(rechazo): CuerpoJson<Rechazo>,
) -> Result<Json<HorasExtra>, ErrorApi> {
    exigir_rol(&actual, &[Rol::Supervisor, Rol::Rrhh])?;
    Ok(Json(aprobaciones::rechazar(&estado, &actual.usuario, ip_cliente(&cabeceras), id, rechazo).await?))
}
