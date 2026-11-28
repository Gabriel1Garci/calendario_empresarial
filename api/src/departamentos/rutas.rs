//! Patrón Controlador (controladores delgados): cada handler exige el rol permitido, traduce HTTP a una llamada
//! del servicio y devuelve el resultado como JSON. Aquí no hay reglas de negocio ni SQL.

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{get, put};
use axum::{Json, Router};

use crate::auth::middleware::{exigir_rol, ip_cliente, UsuarioActual};
use crate::departamentos::modelo::{
    CambiosDepartamento, DepartamentoPublico, NuevoDepartamento, NuevoHorario, NuevosLimites, SupervisorResumen,
};
use crate::departamentos::servicio;
use crate::error::ErrorApi;
use crate::estado::EstadoApp;
use crate::extractores::{CuerpoJson, RutaJson};
use crate::roles::Rol;

/// Rutas de departamentos, listas para unir al router principal.
pub fn rutas() -> Router<EstadoApp> {
    Router::new()
        .route("/api/departamentos", get(listar).post(crear))
        .route("/api/departamentos/{id}", put(editar))
        .route("/api/departamentos/{id}/limites", put(cambiar_limites))
        .route("/api/departamentos/{id}/horario", put(cambiar_horario))
        .route("/api/departamentos/{id}/candidatos-supervisor", get(candidatos_supervisor))
}

/// Lista los departamentos (RRHH, Admin y Gerencia).
async fn listar(
    State(estado): State<EstadoApp>,
    actual: UsuarioActual,
) -> Result<Json<Vec<DepartamentoPublico>>, ErrorApi> {
    exigir_rol(&actual, &[Rol::Rrhh, Rol::Admin, Rol::Gerencia])?;
    Ok(Json(servicio::listar(&estado).await?))
}

/// Crea un departamento (solo RRHH); responde 201.
async fn crear(
    State(estado): State<EstadoApp>,
    cabeceras: HeaderMap,
    actual: UsuarioActual,
    CuerpoJson(nuevo): CuerpoJson<NuevoDepartamento>,
) -> Result<(StatusCode, Json<DepartamentoPublico>), ErrorApi> {
    exigir_rol(&actual, &[Rol::Rrhh])?;
    let creado = servicio::crear(&estado, actual.usuario.id, ip_cliente(&cabeceras), nuevo).await?;
    Ok((StatusCode::CREATED, Json(creado)))
}

/// Cambia el nombre y el supervisor de un departamento (solo RRHH).
async fn editar(
    State(estado): State<EstadoApp>,
    cabeceras: HeaderMap,
    actual: UsuarioActual,
    RutaJson(id): RutaJson<u64>,
    CuerpoJson(cambios): CuerpoJson<CambiosDepartamento>,
) -> Result<Json<DepartamentoPublico>, ErrorApi> {
    exigir_rol(&actual, &[Rol::Rrhh])?;
    Ok(Json(servicio::editar(&estado, actual.usuario.id, ip_cliente(&cabeceras), id, cambios).await?))
}

/// Cambia los cupos de ausencia simultánea (solo RRHH).
async fn cambiar_limites(
    State(estado): State<EstadoApp>,
    cabeceras: HeaderMap,
    actual: UsuarioActual,
    RutaJson(id): RutaJson<u64>,
    CuerpoJson(limites): CuerpoJson<NuevosLimites>,
) -> Result<Json<DepartamentoPublico>, ErrorApi> {
    exigir_rol(&actual, &[Rol::Rrhh])?;
    Ok(Json(servicio::cambiar_limites(&estado, actual.usuario.id, ip_cliente(&cabeceras), id, limites).await?))
}

/// Cambia el horario base, vigente desde hoy (solo RRHH).
async fn cambiar_horario(
    State(estado): State<EstadoApp>,
    cabeceras: HeaderMap,
    actual: UsuarioActual,
    RutaJson(id): RutaJson<u64>,
    CuerpoJson(horario): CuerpoJson<NuevoHorario>,
) -> Result<Json<DepartamentoPublico>, ErrorApi> {
    exigir_rol(&actual, &[Rol::Rrhh])?;
    Ok(Json(servicio::cambiar_horario(&estado, actual.usuario.id, ip_cliente(&cabeceras), id, horario).await?))
}

/// Lista a los supervisores activos del departamento que se pueden asignar como su supervisor (solo RRHH).
async fn candidatos_supervisor(
    State(estado): State<EstadoApp>,
    actual: UsuarioActual,
    RutaJson(id): RutaJson<u64>,
) -> Result<Json<Vec<SupervisorResumen>>, ErrorApi> {
    exigir_rol(&actual, &[Rol::Rrhh])?;
    Ok(Json(servicio::candidatos_supervisor(&estado, id).await?))
}
