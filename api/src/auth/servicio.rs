//! Capa de servicio: la lógica del login (límite, bloqueo, auditoría) separada del handler HTTP,
//! que así queda delgado. Habla con los repositorios de usuarios y sesiones.

use serde_json::json;

use crate::auditoria::{self, EventoAuditoria};
use crate::auth::contrasena::verificar;
use crate::auth::sesion;
use crate::error::ErrorApi;
use crate::estado::EstadoApp;
use crate::usuarios::modelo::{normalizar_correo, Usuario};
use crate::usuarios::repo;

/// Valida las credenciales y abre una sesión; devuelve el usuario y el token en claro.
/// Orden: límite por IP, correo, bloqueo, estado activo, contraseña.
/// Correo inexistente, usuario inactivo y contraseña mala dan el mismo 401 para que nadie pueda
/// descubrir qué correos existen.
pub async fn iniciar_sesion(
    estado: &EstadoApp,
    ip: Option<String>,
    correo: &str,
    contrasena: &str,
) -> Result<(Usuario, String), ErrorApi> {
    if !estado.limitador.permitir(ip.as_deref().unwrap_or("desconocida")) {
        return Err(ErrorApi::DemasiadosIntentos);
    }
    let correo = normalizar_correo(correo);
    let Some(usuario) = repo::buscar_por_correo(&estado.pool, &correo).await? else {
        auditar(estado, None, "login_fallido", Some(json!({"correo": correo})), &ip).await?;
        return Err(ErrorApi::CredencialesInvalidas);
    };
    if usuario.bloqueado {
        return Err(ErrorApi::Bloqueado);
    }
    if !usuario.activo {
        return Err(ErrorApi::CredencialesInvalidas);
    }
    if !verificar(contrasena, &usuario.hash_contrasena) {
        let quedo_bloqueado = repo::registrar_fallo(&estado.pool, usuario.id).await?;
        auditar(estado, Some(usuario.id), "login_fallido", Some(json!({"correo": correo})), &ip).await?;
        if quedo_bloqueado {
            auditar(estado, Some(usuario.id), "usuario_bloqueado", None, &ip).await?;
            return Err(ErrorApi::Bloqueado);
        }
        return Err(ErrorApi::CredencialesInvalidas);
    }
    repo::reiniciar_intentos(&estado.pool, usuario.id).await?;
    let token = sesion::crear(&estado.pool, usuario.id).await?;
    auditar(estado, Some(usuario.id), "login_exitoso", None, &ip).await?;
    Ok((usuario, token))
}

/// Cierra la sesión y audita el `logout`.
pub async fn cerrar_sesion(estado: &EstadoApp, usuario_id: u64, token: &str, ip: Option<String>) -> Result<(), ErrorApi> {
    sesion::cerrar(&estado.pool, token).await?;
    auditar(estado, Some(usuario_id), "logout", None, &ip).await
}

/// Registra un evento de autenticación sobre la entidad `usuario`.
async fn auditar(
    estado: &EstadoApp,
    usuario_id: Option<u64>,
    accion: &str,
    valor_nuevo: Option<serde_json::Value>,
    ip: &Option<String>,
) -> Result<(), ErrorApi> {
    auditoria::registrar(
        &estado.pool,
        EventoAuditoria {
            usuario_id,
            en_nombre_de: None,
            accion,
            entidad: "usuario",
            entidad_id: usuario_id.map(|id| id.to_string()),
            valor_anterior: None,
            valor_nuevo,
            ip: ip.clone(),
        },
    )
    .await
}
