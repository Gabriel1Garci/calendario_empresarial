//! Patrón Controlador (controladores delgados): cada handler exige el rol permitido, traduce HTTP a una llamada
//! del servicio y devuelve el resultado como JSON. Aquí no hay reglas de negocio ni SQL.

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{get, post, put};
use axum::{Json, Router};

use crate::auth::middleware::{exigir_rol, ip_cliente, UsuarioActual};
use crate::error::ErrorApi;
use crate::estado::EstadoApp;
use crate::extractores::{ConsultaJson, CuerpoJson, RutaJson};
use crate::roles::Rol;
use crate::solicitudes::modelo::{ConsultaDisponibilidad, Disponibilidad, NuevaSolicitud, SolicitudPublica};
use crate::solicitudes::servicio;

/// Roles que pueden pedir y consultar sus solicitudes.
const ROLES_QUE_PIDEN: [Rol; 3] = [Rol::Colaborador, Rol::Supervisor, Rol::Rrhh];

/// Rutas de solicitudes, listas para unir al router principal.
pub fn rutas() -> Router<EstadoApp> {
    Router::new()
        .route("/api/solicitudes", post(crear))
        .route("/api/solicitudes/mias", get(mias))
        .route("/api/solicitudes/disponibilidad", get(disponibilidad))
        .route("/api/solicitudes/{id}", put(reenviar))
        .route("/api/solicitudes/{id}/cancelar", post(cancelar))
}

/// Pide una solicitud nueva; responde 201.
async fn crear(
    State(estado): State<EstadoApp>,
    cabeceras: HeaderMap,
    actual: UsuarioActual,
    CuerpoJson(nueva): CuerpoJson<NuevaSolicitud>,
) -> Result<(StatusCode, Json<SolicitudPublica>), ErrorApi> {
    exigir_rol(&actual, &ROLES_QUE_PIDEN)?;
    let creada = servicio::crear(&estado, &actual.usuario, ip_cliente(&cabeceras), nueva).await?;
    Ok((StatusCode::CREATED, Json(creada)))
}

/// Lista las solicitudes de la persona, las más recientes primero.
async fn mias(
    State(estado): State<EstadoApp>,
    actual: UsuarioActual,
) -> Result<Json<Vec<SolicitudPublica>>, ErrorApi> {
    exigir_rol(&actual, &ROLES_QUE_PIDEN)?;
    Ok(Json(servicio::mias(&estado, &actual.usuario).await?))
}

/// Días llenos, feriados y franjas llenas del departamento de la persona en un rango de fechas.
async fn disponibilidad(
    State(estado): State<EstadoApp>,
    actual: UsuarioActual,
    ConsultaJson(consulta): ConsultaJson<ConsultaDisponibilidad>,
) -> Result<Json<Disponibilidad>, ErrorApi> {
    exigir_rol(&actual, &ROLES_QUE_PIDEN)?;
    Ok(Json(servicio::disponibilidad(&estado, &actual.usuario, consulta.desde, consulta.hasta).await?))
}

/// Reenvía una solicitud devuelta con datos corregidos.
async fn reenviar(
    State(estado): State<EstadoApp>,
    cabeceras: HeaderMap,
    actual: UsuarioActual,
    RutaJson(id): RutaJson<u64>,
    CuerpoJson(nueva): CuerpoJson<NuevaSolicitud>,
) -> Result<Json<SolicitudPublica>, ErrorApi> {
    exigir_rol(&actual, &ROLES_QUE_PIDEN)?;
    Ok(Json(servicio::reenviar(&estado, &actual.usuario, ip_cliente(&cabeceras), id, nueva).await?))
}

/// Cancela una solicitud (la persona que la pidió, o RRHH si está aprobada).
async fn cancelar(
    State(estado): State<EstadoApp>,
    cabeceras: HeaderMap,
    actual: UsuarioActual,
    RutaJson(id): RutaJson<u64>,
) -> Result<Json<SolicitudPublica>, ErrorApi> {
    exigir_rol(&actual, &ROLES_QUE_PIDEN)?;
    Ok(Json(servicio::cancelar(&estado, &actual.usuario, ip_cliente(&cabeceras), id).await?))
}
