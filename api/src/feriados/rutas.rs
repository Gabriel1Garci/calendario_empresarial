//! Patrón Controlador (controladores delgados): cada handler exige el rol permitido, traduce HTTP a una llamada
//! del servicio y devuelve JSON. Aquí no hay reglas de negocio ni SQL.

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{get, put};
use axum::{Json, Router};
use serde::Deserialize;

use crate::auth::middleware::{exigir_rol, ip_cliente, UsuarioActual};
use crate::error::ErrorApi;
use crate::estado::EstadoApp;
use crate::extractores::{ConsultaJson, CuerpoJson, RutaJson};
use crate::feriados::modelo::{DatosEdicionFeriado, DatosFeriado, Feriado};
use crate::feriados::servicio;
use crate::roles::Rol;

/// Parámetros de consulta de la lista de feriados.
#[derive(Debug, Deserialize)]
struct ConsultaFeriados {
    anio: Option<i32>,
}

/// Rutas de feriados, listas para unir al router principal.
pub fn rutas() -> Router<EstadoApp> {
    Router::new().route("/api/feriados", get(listar).post(crear)).route("/api/feriados/{id}", put(editar))
}

/// Lista los feriados de un año (cualquier sesión; quien no es RRHH solo ve los activos).
async fn listar(
    State(estado): State<EstadoApp>,
    actual: UsuarioActual,
    ConsultaJson(consulta): ConsultaJson<ConsultaFeriados>,
) -> Result<Json<Vec<Feriado>>, ErrorApi> {
    let es_rrhh = actual.usuario.rol == Rol::Rrhh;
    Ok(Json(servicio::listar(&estado, consulta.anio, es_rrhh).await?))
}

/// Crea uno o varios feriados (uno por día del rango; solo RRHH); responde 201 con los creados.
async fn crear(
    State(estado): State<EstadoApp>,
    cabeceras: HeaderMap,
    actual: UsuarioActual,
    CuerpoJson(datos): CuerpoJson<DatosFeriado>,
) -> Result<(StatusCode, Json<Vec<Feriado>>), ErrorApi> {
    exigir_rol(&actual, &[Rol::Rrhh])?;
    let creado = servicio::crear(&estado, actual.usuario.id, ip_cliente(&cabeceras), datos).await?;
    Ok((StatusCode::CREATED, Json(creado)))
}

/// Reemplaza un feriado (solo RRHH).
async fn editar(
    State(estado): State<EstadoApp>,
    cabeceras: HeaderMap,
    actual: UsuarioActual,
    RutaJson(id): RutaJson<u64>,
    CuerpoJson(datos): CuerpoJson<DatosEdicionFeriado>,
) -> Result<Json<Feriado>, ErrorApi> {
    exigir_rol(&actual, &[Rol::Rrhh])?;
    Ok(Json(servicio::editar(&estado, actual.usuario.id, ip_cliente(&cabeceras), id, datos).await?))
}
