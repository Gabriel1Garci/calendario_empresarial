//! Patrón Controlador (controladores delgados): cada handler exige el rol permitido, traduce HTTP a una llamada
//! del servicio y devuelve JSON. Aquí no hay reglas de negocio ni SQL.

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{get, post, put};
use axum::{Json, Router};

use crate::auth::middleware::{exigir_rol, ip_cliente, UsuarioActual};
use crate::error::ErrorApi;
use crate::estado::EstadoApp;
use crate::extractores::{ConsultaJson, CuerpoJson, RutaJson};
use crate::roles::Rol;
use crate::saldo::modelo::{
    ConsultaEmpleados, DatosLaborales, DetalleEmpleado, DetalleSaldo, EmpleadoPublico, NuevoAjuste, PaginaEmpleados,
};
use crate::saldo::servicio;

/// Roles que acumulan y consultan su propio saldo.
const ROLES_CON_SALDO: [Rol; 3] = [Rol::Colaborador, Rol::Supervisor, Rol::Rrhh];

/// Rutas del saldo y de empleados, listas para unir al router principal.
pub fn rutas() -> Router<EstadoApp> {
    Router::new()
        .route("/api/saldo/mio", get(mio))
        .route("/api/empleados", get(listar))
        .route("/api/empleados/{id}", get(detalle))
        .route("/api/empleados/{id}/ajustes", post(ajustar))
        .route("/api/empleados/{id}/datos-laborales", put(datos_laborales))
}

/// Mi saldo y mi historial de ajustes.
async fn mio(State(estado): State<EstadoApp>, actual: UsuarioActual) -> Result<Json<DetalleSaldo>, ErrorApi> {
    exigir_rol(&actual, &ROLES_CON_SALDO)?;
    Ok(Json(servicio::mi_saldo(&estado, actual.usuario.id).await?))
}

/// Empleados con su saldo, paginados (solo RRHH).
async fn listar(
    State(estado): State<EstadoApp>,
    actual: UsuarioActual,
    ConsultaJson(consulta): ConsultaJson<ConsultaEmpleados>,
) -> Result<Json<PaginaEmpleados>, ErrorApi> {
    exigir_rol(&actual, &[Rol::Rrhh])?;
    Ok(Json(servicio::listar_empleados(&estado, consulta).await?))
}

/// Un empleado con su historial de ajustes (solo RRHH).
async fn detalle(
    State(estado): State<EstadoApp>,
    actual: UsuarioActual,
    RutaJson(id): RutaJson<u64>,
) -> Result<Json<DetalleEmpleado>, ErrorApi> {
    exigir_rol(&actual, &[Rol::Rrhh])?;
    Ok(Json(servicio::detalle_empleado(&estado, id).await?))
}

/// Agrega un ajuste al saldo de un empleado (solo RRHH); responde 201.
async fn ajustar(
    State(estado): State<EstadoApp>,
    cabeceras: HeaderMap,
    actual: UsuarioActual,
    RutaJson(id): RutaJson<u64>,
    CuerpoJson(ajuste): CuerpoJson<NuevoAjuste>,
) -> Result<(StatusCode, Json<DetalleEmpleado>), ErrorApi> {
    exigir_rol(&actual, &[Rol::Rrhh])?;
    let detalle = servicio::ajustar(&estado, actual.usuario.id, ip_cliente(&cabeceras), id, ajuste).await?;
    Ok((StatusCode::CREATED, Json(detalle)))
}

/// Completa la fecha de ingreso y el salario de un empleado (solo RRHH, no los propios).
async fn datos_laborales(
    State(estado): State<EstadoApp>,
    cabeceras: HeaderMap,
    actual: UsuarioActual,
    RutaJson(id): RutaJson<u64>,
    CuerpoJson(datos): CuerpoJson<DatosLaborales>,
) -> Result<Json<EmpleadoPublico>, ErrorApi> {
    exigir_rol(&actual, &[Rol::Rrhh])?;
    Ok(Json(servicio::editar_datos_laborales(&estado, actual.usuario.id, ip_cliente(&cabeceras), id, datos).await?))
}
