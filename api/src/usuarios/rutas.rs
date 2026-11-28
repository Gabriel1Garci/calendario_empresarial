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
use crate::usuarios::modelo::{
    CambiosUsuario, ConsultaPaginada, NuevoUsuario, PaginaUsuarios, SolicitudContrasenaTemporal, UsuarioPublico,
};
use crate::usuarios::servicio;

/// Rutas de gestión de usuarios, listas para unir al router principal.
pub fn rutas() -> Router<EstadoApp> {
    Router::new()
        .route("/api/usuarios", get(listar).post(crear))
        .route("/api/usuarios/{id}", put(editar))
        .route("/api/usuarios/{id}/desactivar", post(desactivar))
        .route("/api/usuarios/{id}/activar", post(activar))
        .route("/api/usuarios/{id}/desbloquear", post(desbloquear))
        .route("/api/usuarios/{id}/contrasena-temporal", post(contrasena_temporal))
}

/// Lista los usuarios paginados (Admin y RRHH; RRHH la ve solo para elegir a quién asignar una contraseña temporal).
async fn listar(
    State(estado): State<EstadoApp>,
    actual: UsuarioActual,
    ConsultaJson(consulta): ConsultaJson<ConsultaPaginada>,
) -> Result<Json<PaginaUsuarios>, ErrorApi> {
    exigir_rol(&actual, &[Rol::Admin, Rol::Rrhh])?;
    Ok(Json(servicio::listar(&estado, consulta).await?))
}

/// Crea un usuario (solo Admin); responde 201.
async fn crear(
    State(estado): State<EstadoApp>,
    cabeceras: HeaderMap,
    actual: UsuarioActual,
    CuerpoJson(nuevo): CuerpoJson<NuevoUsuario>,
) -> Result<(StatusCode, Json<UsuarioPublico>), ErrorApi> {
    exigir_rol(&actual, &[Rol::Admin])?;
    let creado = servicio::crear(&estado, actual.usuario.id, ip_cliente(&cabeceras), nuevo).await?;
    Ok((StatusCode::CREATED, Json(creado)))
}

/// Edita los campos presentes de un usuario (solo Admin).
async fn editar(
    State(estado): State<EstadoApp>,
    cabeceras: HeaderMap,
    actual: UsuarioActual,
    RutaJson(id): RutaJson<u64>,
    CuerpoJson(cambios): CuerpoJson<CambiosUsuario>,
) -> Result<Json<UsuarioPublico>, ErrorApi> {
    exigir_rol(&actual, &[Rol::Admin])?;
    Ok(Json(servicio::editar(&estado, actual.usuario.id, ip_cliente(&cabeceras), id, cambios).await?))
}

/// Desactiva un usuario y cierra sus sesiones (solo Admin).
async fn desactivar(
    State(estado): State<EstadoApp>,
    cabeceras: HeaderMap,
    actual: UsuarioActual,
    RutaJson(id): RutaJson<u64>,
) -> Result<Json<UsuarioPublico>, ErrorApi> {
    exigir_rol(&actual, &[Rol::Admin])?;
    Ok(Json(servicio::desactivar(&estado, actual.usuario.id, ip_cliente(&cabeceras), id).await?))
}

/// Reactiva un usuario (solo Admin).
async fn activar(
    State(estado): State<EstadoApp>,
    cabeceras: HeaderMap,
    actual: UsuarioActual,
    RutaJson(id): RutaJson<u64>,
) -> Result<Json<UsuarioPublico>, ErrorApi> {
    exigir_rol(&actual, &[Rol::Admin])?;
    Ok(Json(servicio::activar(&estado, actual.usuario.id, ip_cliente(&cabeceras), id).await?))
}

/// Quita el bloqueo por intentos fallidos (solo Admin).
async fn desbloquear(
    State(estado): State<EstadoApp>,
    cabeceras: HeaderMap,
    actual: UsuarioActual,
    RutaJson(id): RutaJson<u64>,
) -> Result<Json<UsuarioPublico>, ErrorApi> {
    exigir_rol(&actual, &[Rol::Admin])?;
    Ok(Json(servicio::desbloquear(&estado, actual.usuario.id, ip_cliente(&cabeceras), id).await?))
}

/// Asigna una contraseña temporal (Admin o RRHH; qué destinatarios puede cada uno lo decide el servicio).
async fn contrasena_temporal(
    State(estado): State<EstadoApp>,
    cabeceras: HeaderMap,
    actual: UsuarioActual,
    RutaJson(id): RutaJson<u64>,
    CuerpoJson(solicitud): CuerpoJson<SolicitudContrasenaTemporal>,
) -> Result<Json<UsuarioPublico>, ErrorApi> {
    exigir_rol(&actual, &[Rol::Admin, Rol::Rrhh])?;
    let ip = ip_cliente(&cabeceras);
    let asignada = servicio::asignar_contrasena_temporal(
        &estado,
        actual.usuario.id,
        actual.usuario.rol,
        ip,
        id,
        &solicitud.contrasena_temporal,
    )
    .await?;
    Ok(Json(asignada))
}
