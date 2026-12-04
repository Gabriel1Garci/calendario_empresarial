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
use crate::incidencias::modelo::{DecisionDeRrhh, Incidencia, NuevaIncidencia};
use crate::incidencias::servicio;
use crate::roles::Rol;

/// Roles que registran incidencias propias y consultan las suyas.
const ROLES_QUE_REGISTRAN: [Rol; 3] = [Rol::Colaborador, Rol::Supervisor, Rol::Rrhh];

/// Rutas de incidencias, listas para unir al router principal.
pub fn rutas() -> Router<EstadoApp> {
    Router::new()
        .route("/api/incidencias", post(registrar))
        .route("/api/incidencias/mias", get(mias))
        .route("/api/incidencias/departamento", get(del_departamento))
        .route("/api/incidencias/pendientes", get(pendientes))
        .route("/api/incidencias/{id}/decidir", post(decidir))
}

/// Registra una ausencia o una tardanza; responde 201.
async fn registrar(
    State(estado): State<EstadoApp>,
    cabeceras: HeaderMap,
    actual: UsuarioActual,
    CuerpoJson(nueva): CuerpoJson<NuevaIncidencia>,
) -> Result<(StatusCode, Json<Incidencia>), ErrorApi> {
    exigir_rol(&actual, &ROLES_QUE_REGISTRAN)?;
    let creada = servicio::registrar(&estado, &actual.usuario, ip_cliente(&cabeceras), nueva).await?;
    Ok((StatusCode::CREATED, Json(creada)))
}

/// Incidencias de la persona, las más recientes primero.
async fn mias(State(estado): State<EstadoApp>, actual: UsuarioActual) -> Result<Json<Vec<Incidencia>>, ErrorApi> {
    exigir_rol(&actual, &ROLES_QUE_REGISTRAN)?;
    Ok(Json(servicio::mias(&estado, &actual.usuario).await?))
}

/// Incidencias del departamento que lidera el supervisor, sin las suyas.
async fn del_departamento(
    State(estado): State<EstadoApp>,
    actual: UsuarioActual,
) -> Result<Json<Vec<Incidencia>>, ErrorApi> {
    exigir_rol(&actual, &[Rol::Supervisor])?;
    Ok(Json(servicio::del_departamento(&estado, &actual.usuario).await?))
}

/// Incidencias que espera decidir RRHH, por orden de llegada.
async fn pendientes(State(estado): State<EstadoApp>, actual: UsuarioActual) -> Result<Json<Vec<Incidencia>>, ErrorApi> {
    exigir_rol(&actual, &[Rol::Rrhh])?;
    Ok(Json(servicio::pendientes(&estado).await?))
}

/// RRHH justifica o no justifica una incidencia registrada.
async fn decidir(
    State(estado): State<EstadoApp>,
    cabeceras: HeaderMap,
    actual: UsuarioActual,
    RutaJson(id): RutaJson<u64>,
    CuerpoJson(cuerpo): CuerpoJson<DecisionDeRrhh>,
) -> Result<Json<Incidencia>, ErrorApi> {
    exigir_rol(&actual, &[Rol::Rrhh])?;
    Ok(Json(servicio::decidir(&estado, &actual.usuario, ip_cliente(&cabeceras), id, cuerpo.decision).await?))
}
