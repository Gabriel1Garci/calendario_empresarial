//! Patrón Capa de servicio: la lógica del login (límite, bloqueo, auditoría) separada del handler HTTP,
//! que así queda delgado. Habla con los repositorios de usuarios y sesiones.

use serde_json::json;

use crate::auditoria::{self, EventoAuditoria};
use crate::auth::contrasena::verificar;
use crate::auth::sesion;
use crate::error::ErrorApi;
use crate::estado::EstadoApp;
use crate::usuarios::modelo::{normalizar_correo, Usuario};
use crate::usuarios::repo;

/// Hash Argon2id válido de una contraseña que nadie usa. Cuando el correo no existe o el usuario está inactivo
/// se verifica contra este hash para que esas rutas tarden lo mismo que una contraseña mala real; si no,
/// la diferencia de tiempo (Argon2 tarda decenas de ms) permitiría descubrir qué correos existen.
const HASH_FICTICIO: &str = "$argon2id$v=19$m=19456,t=2,p=1$LJEXxej272b0tw5u1ISWNA$oDGy4zprd/zUFziY2BMv87uSwj2MFWhqn7lQXrOOrmk";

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
        verificar(contrasena, HASH_FICTICIO);
        auditar(estado, None, "login_fallido", Some(json!({"correo": correo})), &ip).await?;
        return Err(ErrorApi::CredencialesInvalidas);
    };
    if usuario.bloqueado {
        return Err(ErrorApi::Bloqueado);
    }
    if !usuario.activo {
        verificar(contrasena, HASH_FICTICIO);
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

#[cfg(test)]
mod pruebas {
    use super::*;
    use argon2::{Argon2, Params, PasswordHash};

    /// Si el hash ficticio no se pudiera leer, `verificar` devolvería false al instante y la protección
    /// contra medir tiempos no haría nada; por eso se comprueba que sea Argon2id con los parámetros por defecto.
    #[test]
    fn hash_ficticio_es_argon2id_con_parametros_por_defecto() {
        let hash = PasswordHash::new(HASH_FICTICIO).expect("el hash ficticio debe ser un PHC válido");
        assert_eq!(hash.algorithm.as_str(), "argon2id");
        let parametros = Params::try_from(&hash).expect("parámetros legibles");
        let por_defecto = Argon2::default().params().clone();
        assert_eq!(parametros.m_cost(), por_defecto.m_cost());
        assert_eq!(parametros.t_cost(), por_defecto.t_cost());
        assert_eq!(parametros.p_cost(), por_defecto.p_cost());
    }
}
