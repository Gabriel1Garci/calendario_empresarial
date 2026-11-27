//! Patrón Capa de servicio: la lógica del login (límite, bloqueo, auditoría) separada del handler HTTP,
//! que así queda delgado. Habla con los repositorios de usuarios y sesiones.

use serde_json::json;

use crate::auditoria::{self, EventoAuditoria};
use crate::auth::contrasena::{hashear, validar_politica, verificar};
use crate::auth::middleware::UsuarioActual;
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
    // Todo intento fallido se audita (spec 6.8), también sobre cuentas bloqueadas o inactivas, con el motivo.
    if usuario.bloqueado {
        auditar(estado, Some(usuario.id), "login_fallido", Some(json!({"correo": correo, "motivo": "bloqueado"})), &ip).await?;
        return Err(ErrorApi::Bloqueado);
    }
    if !usuario.activo {
        verificar(contrasena, HASH_FICTICIO);
        auditar(estado, Some(usuario.id), "login_fallido", Some(json!({"correo": correo, "motivo": "inactivo"})), &ip).await?;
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
    sesion::borrar_vencidas(&estado.pool).await?;
    let token = sesion::crear(&estado.pool, usuario.id).await?;
    auditar(estado, Some(usuario.id), "login_exitoso", None, &ip).await?;
    Ok((usuario, token))
}

/// Cierra la sesión y audita el `logout`.
pub async fn cerrar_sesion(estado: &EstadoApp, usuario_id: u64, token: &str, ip: Option<String>) -> Result<(), ErrorApi> {
    sesion::cerrar(&estado.pool, token).await?;
    auditar(estado, Some(usuario_id), "logout", None, &ip).await
}

/// Cambia la contraseña del usuario de la sesión. Orden de las comprobaciones: la actual es correcta,
/// la nueva es distinta, la nueva cumple la política. Luego, en una sola transacción: guarda el hash,
/// baja `debe_cambiar_contrasena`, cierra las demás sesiones y audita (sin guardar ninguna contraseña).
/// Se cierran las otras sesiones porque, si alguien más conocía la contraseña vieja, su sesión no debe sobrevivir.
pub async fn cambiar_contrasena(
    estado: &EstadoApp,
    actual: &UsuarioActual,
    ip: Option<String>,
    contrasena_actual: &str,
    contrasena_nueva: &str,
) -> Result<(), ErrorApi> {
    if !verificar(contrasena_actual, &actual.usuario.hash_contrasena) {
        return Err(ErrorApi::Validacion {
            codigo: "contrasena_actual_incorrecta",
            mensaje: "La contraseña actual no es correcta.".into(),
        });
    }
    if contrasena_nueva == contrasena_actual {
        return Err(ErrorApi::Validacion {
            codigo: "contrasena_igual",
            mensaje: "La nueva contraseña debe ser distinta de la actual.".into(),
        });
    }
    validar_politica(contrasena_nueva)?;
    // El hash (trabajo de CPU) se calcula antes de abrir la transacción para no retener candados mientras tanto.
    let hash = hashear(contrasena_nueva)?;
    let usuario_id = actual.usuario.id;
    let mut transaccion = estado.pool.begin().await?;
    repo::guardar_contrasena(&mut *transaccion, usuario_id, &hash).await?;
    sesion::cerrar_otras(&mut *transaccion, usuario_id, &actual.token).await?;
    auditoria::registrar(
        &mut *transaccion,
        EventoAuditoria {
            usuario_id: Some(usuario_id),
            en_nombre_de: None,
            accion: "contrasena_cambiada",
            entidad: "usuario",
            entidad_id: Some(usuario_id.to_string()),
            valor_anterior: None,
            valor_nuevo: None,
            ip,
        },
    )
    .await?;
    transaccion.commit().await?;
    Ok(())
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
