//! Patrón Semilla al arrancar (inicialización idempotente): crea el primer administrador desde las variables
//! de entorno para poder entrar la primera vez. Si ya hay un admin activo, o su cédula o correo están ocupados,
//! no hace nada, así que se puede ejecutar en cada arranque sin riesgo.

use serde_json::json;

use crate::auditoria::{self, EventoAuditoria};
use crate::auth::contrasena::{hashear, validar_politica};
use crate::config::Config;
use crate::error::ErrorApi;
use crate::roles::Rol;
use crate::usuarios::modelo::NuevoUsuario;
use crate::usuarios::repo;
use crate::usuarios::servicio::validar_correo;

/// Cédula fija del administrador inicial.
const CEDULA_ADMIN_INICIAL: &str = "ADMIN-0";

/// Crea el administrador inicial si hace falta. Una contraseña débil no tumba el servidor: se avisa en el log
/// (sin mostrar la contraseña) y no se crea nadie.
pub async fn crear_admin_inicial(pool: &sqlx::MySqlPool, config: &Config) -> Result<(), ErrorApi> {
    let (Some(correo), Some(contrasena)) = (&config.admin_inicial_correo, &config.admin_inicial_contrasena) else {
        return Ok(());
    };
    if repo::existe_admin_activo(pool).await? {
        return Ok(());
    }
    if let Err(error) = validar_politica(contrasena) {
        tracing::warn!("no se crea el admin inicial porque ADMIN_INICIAL_CONTRASENA no cumple la política: {error}");
        return Ok(());
    }
    // Se reutiliza la validación de la API; un correo de ejemplo sin `@` no tumba el servidor.
    let Ok(correo) = validar_correo(correo) else {
        tracing::warn!("no se crea el admin inicial porque ADMIN_INICIAL_CORREO no es un correo válido");
        return Ok(());
    };
    // Si la cédula o el correo ya existen (por ejemplo un admin desactivado), insertar chocaría con UNIQUE y
    // el servidor fallaría en cada arranque: mejor avisar y seguir.
    if repo::existe_cedula_o_correo(pool, CEDULA_ADMIN_INICIAL, &correo).await? {
        tracing::warn!("no se crea el admin inicial: ya existe un usuario con la cédula {CEDULA_ADMIN_INICIAL} o con el correo {correo}");
        return Ok(());
    }
    let nuevo = NuevoUsuario {
        nombre: "Administrador".into(),
        apellido: "Inicial".into(),
        cedula: CEDULA_ADMIN_INICIAL.into(),
        correo: correo.clone(),
        rol: Rol::Admin,
        departamento_id: None,
        fecha_ingreso: None,
        salario_mensual: None,
        contrasena_inicial: contrasena.clone(),
    };
    let hash = hashear(contrasena)?;
    // El usuario y su auditoría se guardan juntos o no se guarda ninguno.
    let mut transaccion = pool.begin().await?;
    let id = repo::insertar(&mut *transaccion, &nuevo, &hash).await?;
    auditoria::registrar(
        &mut *transaccion,
        EventoAuditoria {
            usuario_id: None,
            en_nombre_de: None,
            accion: "admin_inicial_creado",
            entidad: "usuario",
            entidad_id: Some(id.to_string()),
            valor_anterior: None,
            valor_nuevo: Some(json!({"correo": correo})),
            ip: None,
        },
    )
    .await?;
    transaccion.commit().await?;
    tracing::info!("admin inicial creado con el correo {correo}");
    Ok(())
}
