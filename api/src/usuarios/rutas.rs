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
    Actor, CambiosUsuario, ConsultaPaginada, NuevoUsuario, PaginaUsuarios, SolicitudContrasenaTemporal, UsuarioPublico,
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

/// Roles que gestionan usuarios. Sobre quién puede actuar cada uno lo decide el servicio (`usuarios::reglas`).
const GESTIONAN_USUARIOS: [Rol; 2] = [Rol::Admin, Rol::Rrhh];

/// Exige un rol que gestione usuarios y arma el actor de la acción.
fn exigir_actor(actual: &UsuarioActual, cabeceras: &HeaderMap) -> Result<Actor, ErrorApi> {
    exigir_rol(actual, &GESTIONAN_USUARIOS)?;
    Ok(Actor { id: actual.usuario.id, rol: actual.usuario.rol, ip: ip_cliente(cabeceras) })
}

/// Lista los usuarios paginados (Admin y RRHH; a RRHH no le aparece el Admin).
async fn listar(
    State(estado): State<EstadoApp>,
    actual: UsuarioActual,
    ConsultaJson(consulta): ConsultaJson<ConsultaPaginada>,
) -> Result<Json<PaginaUsuarios>, ErrorApi> {
    exigir_rol(&actual, &GESTIONAN_USUARIOS)?;
    Ok(Json(servicio::listar(&estado, actual.usuario.rol, consulta).await?))
}

/// Crea un usuario (Admin y RRHH); responde 201.
async fn crear(
    State(estado): State<EstadoApp>,
    cabeceras: HeaderMap,
    actual: UsuarioActual,
    CuerpoJson(nuevo): CuerpoJson<NuevoUsuario>,
) -> Result<(StatusCode, Json<UsuarioPublico>), ErrorApi> {
    let actor = exigir_actor(&actual, &cabeceras)?;
    let creado = servicio::crear(&estado, &actor, nuevo).await?;
    Ok((StatusCode::CREATED, Json(creado)))
}

/// Edita los campos presentes de un usuario (Admin y RRHH).
async fn editar(
    State(estado): State<EstadoApp>,
    cabeceras: HeaderMap,
    actual: UsuarioActual,
    RutaJson(id): RutaJson<u64>,
    CuerpoJson(cambios): CuerpoJson<CambiosUsuario>,
) -> Result<Json<UsuarioPublico>, ErrorApi> {
    let actor = exigir_actor(&actual, &cabeceras)?;
    Ok(Json(servicio::editar(&estado, &actor, id, cambios).await?))
}

/// Desactiva un usuario y cierra sus sesiones (Admin y RRHH).
async fn desactivar(
    State(estado): State<EstadoApp>,
    cabeceras: HeaderMap,
    actual: UsuarioActual,
    RutaJson(id): RutaJson<u64>,
) -> Result<Json<UsuarioPublico>, ErrorApi> {
    let actor = exigir_actor(&actual, &cabeceras)?;
    Ok(Json(servicio::desactivar(&estado, &actor, id).await?))
}

/// Reactiva un usuario (Admin y RRHH).
async fn activar(
    State(estado): State<EstadoApp>,
    cabeceras: HeaderMap,
    actual: UsuarioActual,
    RutaJson(id): RutaJson<u64>,
) -> Result<Json<UsuarioPublico>, ErrorApi> {
    let actor = exigir_actor(&actual, &cabeceras)?;
    Ok(Json(servicio::activar(&estado, &actor, id).await?))
}

/// Quita el bloqueo por intentos fallidos (Admin y RRHH).
async fn desbloquear(
    State(estado): State<EstadoApp>,
    cabeceras: HeaderMap,
    actual: UsuarioActual,
    RutaJson(id): RutaJson<u64>,
) -> Result<Json<UsuarioPublico>, ErrorApi> {
    let actor = exigir_actor(&actual, &cabeceras)?;
    Ok(Json(servicio::desbloquear(&estado, &actor, id).await?))
}

/// Asigna una contraseña temporal (Admin o RRHH; qué destinatarios puede cada uno lo decide el servicio).
async fn contrasena_temporal(
    State(estado): State<EstadoApp>,
    cabeceras: HeaderMap,
    actual: UsuarioActual,
    RutaJson(id): RutaJson<u64>,
    CuerpoJson(solicitud): CuerpoJson<SolicitudContrasenaTemporal>,
) -> Result<Json<UsuarioPublico>, ErrorApi> {
    let actor = exigir_actor(&actual, &cabeceras)?;
    Ok(Json(servicio::asignar_contrasena_temporal(&estado, &actor, id, &solicitud.contrasena_temporal).await?))
}
