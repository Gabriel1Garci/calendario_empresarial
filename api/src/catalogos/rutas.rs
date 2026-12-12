//! Patrón Controlador (controladores delgados): cada handler exige el rol permitido, traduce HTTP a una llamada
//! del servicio y devuelve JSON. Aquí no hay reglas de negocio ni SQL.

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{get, put};
use axum::{Json, Router};

use crate::auth::middleware::{exigir_rol, ip_cliente, UsuarioActual};
use crate::catalogos::modelo::{DatosEmpresa, DatosMotivo, DatosTipoPermiso, MotivoIncidencia, TipoPermiso};
use crate::catalogos::servicio;
use crate::error::ErrorApi;
use crate::estado::EstadoApp;
use crate::extractores::{CuerpoJson, RutaJson};
use crate::horas_extra::ConfiguracionRecargos;
use crate::planilla::ConfiguracionPlanilla;
use crate::roles::Rol;

/// Rutas de catálogos y recargos, listas para unir al router principal.
pub fn rutas() -> Router<EstadoApp> {
    Router::new()
        .route("/api/catalogos/tipos-permiso", get(listar_tipos).post(crear_tipo))
        .route("/api/catalogos/tipos-permiso/{id}", put(editar_tipo))
        .route("/api/catalogos/motivos", get(listar_motivos).post(crear_motivo))
        .route("/api/catalogos/motivos/{id}", put(editar_motivo))
        .route("/api/catalogos/recargos", get(leer_recargos).put(guardar_recargos))
        .route("/api/empresa", get(leer_datos_empresa))
        .route("/api/catalogos/planilla", get(leer_parametros_planilla).put(guardar_parametros_planilla))
}

/// Nombre de la empresa para la barra de la web. Público: no pide `UsuarioActual`, así que responde igual
/// sin sesión o con una cookie vencida.
async fn leer_datos_empresa(State(estado): State<EstadoApp>) -> Result<Json<DatosEmpresa>, ErrorApi> {
    Ok(Json(servicio::leer_datos_empresa(&estado).await?))
}

/// Indica si la sesión es de RRHH (los demás roles solo ven los registros activos).
fn es_rrhh(actual: &UsuarioActual) -> bool {
    actual.usuario.rol == Rol::Rrhh
}

/// Lista los tipos de permiso (cualquier sesión).
async fn listar_tipos(
    State(estado): State<EstadoApp>,
    actual: UsuarioActual,
) -> Result<Json<Vec<TipoPermiso>>, ErrorApi> {
    Ok(Json(servicio::listar_tipos(&estado, es_rrhh(&actual)).await?))
}

/// Crea un tipo de permiso (solo RRHH); responde 201.
async fn crear_tipo(
    State(estado): State<EstadoApp>,
    cabeceras: HeaderMap,
    actual: UsuarioActual,
    CuerpoJson(datos): CuerpoJson<DatosTipoPermiso>,
) -> Result<(StatusCode, Json<TipoPermiso>), ErrorApi> {
    exigir_rol(&actual, &[Rol::Rrhh])?;
    let creado = servicio::crear_tipo(&estado, actual.usuario.id, ip_cliente(&cabeceras), datos).await?;
    Ok((StatusCode::CREATED, Json(creado)))
}

/// Reemplaza un tipo de permiso (solo RRHH).
async fn editar_tipo(
    State(estado): State<EstadoApp>,
    cabeceras: HeaderMap,
    actual: UsuarioActual,
    RutaJson(id): RutaJson<u64>,
    CuerpoJson(datos): CuerpoJson<DatosTipoPermiso>,
) -> Result<Json<TipoPermiso>, ErrorApi> {
    exigir_rol(&actual, &[Rol::Rrhh])?;
    Ok(Json(servicio::editar_tipo(&estado, actual.usuario.id, ip_cliente(&cabeceras), id, datos).await?))
}

/// Lista los motivos de incidencia (cualquier sesión).
async fn listar_motivos(
    State(estado): State<EstadoApp>,
    actual: UsuarioActual,
) -> Result<Json<Vec<MotivoIncidencia>>, ErrorApi> {
    Ok(Json(servicio::listar_motivos(&estado, es_rrhh(&actual)).await?))
}

/// Crea un motivo de incidencia (solo RRHH); responde 201.
async fn crear_motivo(
    State(estado): State<EstadoApp>,
    cabeceras: HeaderMap,
    actual: UsuarioActual,
    CuerpoJson(datos): CuerpoJson<DatosMotivo>,
) -> Result<(StatusCode, Json<MotivoIncidencia>), ErrorApi> {
    exigir_rol(&actual, &[Rol::Rrhh])?;
    let creado = servicio::crear_motivo(&estado, actual.usuario.id, ip_cliente(&cabeceras), datos).await?;
    Ok((StatusCode::CREATED, Json(creado)))
}

/// Reemplaza un motivo de incidencia (solo RRHH).
async fn editar_motivo(
    State(estado): State<EstadoApp>,
    cabeceras: HeaderMap,
    actual: UsuarioActual,
    RutaJson(id): RutaJson<u64>,
    CuerpoJson(datos): CuerpoJson<DatosMotivo>,
) -> Result<Json<MotivoIncidencia>, ErrorApi> {
    exigir_rol(&actual, &[Rol::Rrhh])?;
    Ok(Json(servicio::editar_motivo(&estado, actual.usuario.id, ip_cliente(&cabeceras), id, datos).await?))
}

/// Devuelve los recargos de horas extra (solo RRHH).
async fn leer_recargos(
    State(estado): State<EstadoApp>,
    actual: UsuarioActual,
) -> Result<Json<ConfiguracionRecargos>, ErrorApi> {
    exigir_rol(&actual, &[Rol::Rrhh])?;
    Ok(Json(servicio::leer_recargos(&estado).await?))
}

/// Reemplaza los recargos de horas extra (solo RRHH).
async fn guardar_recargos(
    State(estado): State<EstadoApp>,
    cabeceras: HeaderMap,
    actual: UsuarioActual,
    CuerpoJson(nuevos): CuerpoJson<ConfiguracionRecargos>,
) -> Result<Json<ConfiguracionRecargos>, ErrorApi> {
    exigir_rol(&actual, &[Rol::Rrhh])?;
    Ok(Json(servicio::guardar_recargos(&estado, actual.usuario.id, ip_cliente(&cabeceras), nuevos).await?))
}

/// Devuelve los parámetros de la planilla (solo RRHH).
async fn leer_parametros_planilla(
    State(estado): State<EstadoApp>,
    actual: UsuarioActual,
) -> Result<Json<ConfiguracionPlanilla>, ErrorApi> {
    exigir_rol(&actual, &[Rol::Rrhh])?;
    Ok(Json(servicio::leer_parametros_planilla(&estado).await?))
}

/// Reemplaza los parámetros de la planilla (solo RRHH).
async fn guardar_parametros_planilla(
    State(estado): State<EstadoApp>,
    cabeceras: HeaderMap,
    actual: UsuarioActual,
    CuerpoJson(nuevos): CuerpoJson<ConfiguracionPlanilla>,
) -> Result<Json<ConfiguracionPlanilla>, ErrorApi> {
    exigir_rol(&actual, &[Rol::Rrhh])?;
    Ok(Json(servicio::guardar_parametros_planilla(&estado, actual.usuario.id, ip_cliente(&cabeceras), nuevos).await?))
}
