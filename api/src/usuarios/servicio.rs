//! Patrón Capa de servicio: aquí viven las reglas de la gestión de usuarios (validaciones, transacciones,
//! auditoría y la regla del último administrador). Las rutas llaman a este módulo y este módulo llama al repositorio.

use rust_decimal::Decimal;
use serde_json::{json, Value};

use crate::auditoria::{self, diferencias, EventoAuditoria};
use crate::auth::contrasena::{hashear, validar_politica};
use crate::auth::sesion;
use crate::departamentos;
use crate::error::ErrorApi;
use crate::estado::EstadoApp;
use crate::roles::Rol;
use crate::solicitudes::reglas::MENSAJE_CAMBIO_DE_DEPARTAMENTO;
use crate::solicitudes;
use crate::usuarios::modelo::{
    normalizar_correo, CambiosUsuario, ConsultaPaginada, NuevoUsuario, PaginaUsuarios, Usuario, UsuarioPublico,
};
use crate::usuarios::repo;
use crate::validacion::validar_texto;

/// Arma un error 400 con código específico.
fn invalido(codigo: &'static str, mensaje: &str) -> ErrorApi {
    ErrorApi::Validacion { codigo, mensaje: mensaje.into() }
}

/// Nombre: 1 a 80 caracteres.
fn validar_nombre(nombre: &str) -> Result<String, ErrorApi> {
    validar_texto(nombre, 80, "nombre_invalido", "El nombre debe tener entre 1 y 80 caracteres.")
}

/// Apellido: 1 a 80 caracteres.
fn validar_apellido(apellido: &str) -> Result<String, ErrorApi> {
    validar_texto(apellido, 80, "apellido_invalido", "El apellido debe tener entre 1 y 80 caracteres.")
}

/// Cédula: 1 a 20 caracteres.
fn validar_cedula(cedula: &str) -> Result<String, ErrorApi> {
    validar_texto(cedula, 20, "cedula_invalida", "La cédula debe tener entre 1 y 20 caracteres.")
}

/// Correo: se normaliza, debe tener un solo `@` con un punto después y máximo 160 caracteres.
pub fn validar_correo(correo: &str) -> Result<String, ErrorApi> {
    let normalizado = normalizar_correo(correo);
    let error = || invalido("correo_invalido", "El correo no es válido.");
    if normalizado.chars().count() > 160 || normalizado.matches('@').count() != 1 {
        return Err(error());
    }
    let (local, dominio) = normalizado.split_once('@').ok_or_else(error)?;
    if local.is_empty() || !dominio.contains('.') {
        return Err(error());
    }
    Ok(normalizado)
}

/// Salario: no negativo (el 0 vale), máximo 2 decimales y que quepa en DECIMAL(12,2) (10 dígitos enteros).
fn validar_salario(salario: Decimal) -> Result<Decimal, ErrorApi> {
    let limite = Decimal::new(10_000_000_000, 0);
    if salario < Decimal::ZERO || salario >= limite || salario.normalize().scale() > 2 {
        return Err(invalido("salario_invalido", "El salario no puede ser negativo y admite máximo 2 decimales."));
    }
    Ok(salario)
}

/// Valida un `NuevoUsuario` completo y lo devuelve con los textos recortados y el correo normalizado.
fn validar_nuevo(mut nuevo: NuevoUsuario) -> Result<NuevoUsuario, ErrorApi> {
    nuevo.nombre = validar_nombre(&nuevo.nombre)?;
    nuevo.apellido = validar_apellido(&nuevo.apellido)?;
    nuevo.cedula = validar_cedula(&nuevo.cedula)?;
    nuevo.correo = validar_correo(&nuevo.correo)?;
    nuevo.salario_mensual = nuevo.salario_mensual.map(validar_salario).transpose()?;
    validar_politica(&nuevo.contrasena_inicial)?;
    Ok(nuevo)
}

/// Aplica sobre el usuario solo los campos presentes de `cambios`, validando cada uno.
fn aplicar_cambios(usuario: &mut Usuario, cambios: CambiosUsuario) -> Result<(), ErrorApi> {
    if let Some(nombre) = cambios.nombre {
        usuario.nombre = validar_nombre(&nombre)?;
    }
    if let Some(apellido) = cambios.apellido {
        usuario.apellido = validar_apellido(&apellido)?;
    }
    if let Some(cedula) = cambios.cedula {
        usuario.cedula = validar_cedula(&cedula)?;
    }
    if let Some(correo) = cambios.correo {
        usuario.correo = validar_correo(&correo)?;
    }
    if let Some(rol) = cambios.rol {
        usuario.rol = rol;
    }
    if let Some(nuevo) = cambios.departamento_id {
        usuario.departamento_id = nuevo;
    }
    if let Some(fecha_ingreso) = cambios.fecha_ingreso {
        usuario.fecha_ingreso = Some(fecha_ingreso);
    }
    if let Some(salario) = cambios.salario_mensual {
        usuario.salario_mensual = Some(validar_salario(salario)?);
    }
    Ok(())
}

/// Regla del último admin: si el usuario es un admin utilizable (activo y no bloqueado) que dejaría de serlo,
/// debe quedar otro. `admins` son los ids ya bloqueados con `FOR UPDATE` por `repo::bloquear_admins_utilizables`.
/// Ese bloqueo se toma ANTES que el de la fila del usuario, siempre en el mismo orden (primero el conjunto de
/// admins, luego la fila): así dos peticiones simultáneas se turnan en vez de esperarse en círculo (deadlock),
/// y la segunda, al continuar, ya ve el resultado de la primera.
fn exigir_otro_admin(admins: &[u64], usuario: &Usuario) -> Result<(), ErrorApi> {
    if usuario.rol != Rol::Admin || !usuario.activo || usuario.bloqueado {
        return Ok(());
    }
    if admins.iter().any(|&id| id != usuario.id) {
        Ok(())
    } else {
        Err(ErrorApi::Conflicto {
            codigo: "ultimo_admin",
            mensaje: "Debe quedar al menos un administrador activo.".into(),
        })
    }
}

/// Convierte un usuario en JSON para auditar (sin el hash, porque pasa por `UsuarioPublico`).
fn a_json(usuario: &Usuario) -> Value {
    serde_json::to_value(UsuarioPublico::from(usuario.clone())).unwrap_or(Value::Null)
}

/// Cantidad de usuarios por página si el cliente no envía `por_pagina`.
const POR_PAGINA_POR_DEFECTO: u64 = 20;
/// Límite máximo permitido por página para evitar consultas enormes.
const POR_PAGINA_MAXIMO: u64 = 100;

/// Valida `pagina` (mínimo 1) y `por_pagina` (1 a 100) con sus valores por defecto; devuelve (pagina, por_pagina).
/// También la usa el listado de empleados, para que ambas listas pidan páginas con las mismas reglas.
pub fn validar_paginacion(pagina: Option<u64>, por_pagina: Option<u64>) -> Result<(u64, u64), ErrorApi> {
    let pagina = pagina.unwrap_or(1);
    if pagina == 0 {
        return Err(invalido("pagina_invalida", "El número de página debe ser al menos 1."));
    }
    let por_pagina = por_pagina.unwrap_or(POR_PAGINA_POR_DEFECTO);
    if por_pagina == 0 || por_pagina > POR_PAGINA_MAXIMO {
        return Err(invalido(
            "por_pagina_invalido",
            "La cantidad por página debe estar entre 1 y 100.",
        ));
    }
    Ok((pagina, por_pagina))
}

/// Lista una página de usuarios ordenados por apellido y nombre, junto con el total para la navegación.
pub async fn listar(estado: &EstadoApp, consulta: ConsultaPaginada) -> Result<PaginaUsuarios, ErrorApi> {
    let (pagina, por_pagina) = validar_paginacion(consulta.pagina, consulta.por_pagina)?;
    let total = repo::contar(&estado.pool).await?;
    let total_paginas = if total == 0 { 1 } else { total.div_ceil(por_pagina) };
    let desplazamiento = (pagina - 1).saturating_mul(por_pagina);
    let usuarios = repo::listar_paginado(&estado.pool, por_pagina, desplazamiento).await?;
    Ok(PaginaUsuarios {
        usuarios: usuarios.into_iter().map(UsuarioPublico::from).collect(),
        pagina,
        por_pagina,
        total,
        total_paginas,
    })
}

/// Crea un usuario con contraseña inicial (queda obligado a cambiarla) y audita `usuario_creado`.
pub async fn crear(
    estado: &EstadoApp,
    actor_id: u64,
    ip: Option<String>,
    nuevo: NuevoUsuario,
) -> Result<UsuarioPublico, ErrorApi> {
    let nuevo = validar_nuevo(nuevo)?;
    let hash = hashear(&nuevo.contrasena_inicial)?;
    let mut transaccion = estado.pool.begin().await?;
    let id = repo::insertar(&mut *transaccion, &nuevo, &hash).await?;
    let creado = repo::buscar_por_id_para_actualizar(&mut transaccion, id).await?.ok_or(ErrorApi::NoEncontrado)?;
    let publico = UsuarioPublico::from(creado);
    let valor_nuevo = serde_json::to_value(&publico).ok();
    registrar_evento(&mut transaccion, actor_id, ip, "usuario_creado", id, None, valor_nuevo).await?;
    transaccion.commit().await?;
    Ok(publico)
}

/// Edita los campos presentes y audita `usuario_editado` con solo lo que cambió (sin evento si nada cambió).
pub async fn editar(
    estado: &EstadoApp,
    actor_id: u64,
    ip: Option<String>,
    id: u64,
    cambios: CambiosUsuario,
) -> Result<UsuarioPublico, ErrorApi> {
    let mut transaccion = estado.pool.begin().await?;
    // Solo un cambio de rol puede quitar un admin; en ese caso se bloquean los admins antes que la fila del usuario.
    let admins = if cambios.rol.is_some() { repo::bloquear_admins_utilizables(&mut transaccion).await? } else { Vec::new() };
    let actual = repo::buscar_por_id_para_actualizar(&mut transaccion, id).await?.ok_or(ErrorApi::NoEncontrado)?;
    let mut modificado = actual.clone();
    aplicar_cambios(&mut modificado, cambios)?;
    if actual.rol == Rol::Admin && modificado.rol != Rol::Admin {
        exigir_otro_admin(&admins, &actual)?;
    }
    repo::actualizar(&mut *transaccion, &modificado).await?;
    // Un supervisor solo puede liderar el departamento donde trabaja: si se muda o deja de ser supervisor,
    // su departamento queda sin supervisor. Va después de bloquear al usuario (orden: usuario, luego departamento).
    let se_muda = modificado.departamento_id != actual.departamento_id;
    let deja_de_ser_supervisor = actual.rol == Rol::Supervisor && modificado.rol != Rol::Supervisor;
    if se_muda || deja_de_ser_supervisor {
        quitar_supervisor_auditado(&mut transaccion, actor_id, &ip, id).await?;
    }
    if se_muda {
        devolver_pendientes_al_mudarse(&mut transaccion, actor_id, &ip, id, actual.departamento_id).await?;
    }
    // Se relee la fila para comparar contra lo que realmente guardó la base (por ejemplo el escalado del salario).
    let guardado = repo::buscar_por_id_para_actualizar(&mut transaccion, id).await?.ok_or(ErrorApi::NoEncontrado)?;
    let (antes, despues) = diferencias(&a_json(&actual), &a_json(&guardado));
    if !antes.is_empty() {
        let (antes, despues) = (Some(Value::Object(antes)), Some(Value::Object(despues)));
        registrar_evento(&mut transaccion, actor_id, ip, "usuario_editado", id, antes, despues).await?;
    }
    transaccion.commit().await?;
    Ok(UsuarioPublico::from(guardado))
}

/// Desactiva al usuario, cierra todas sus sesiones y audita `usuario_desactivado`, todo en una transacción.
pub async fn desactivar(
    estado: &EstadoApp,
    actor_id: u64,
    ip: Option<String>,
    id: u64,
) -> Result<UsuarioPublico, ErrorApi> {
    let mut transaccion = estado.pool.begin().await?;
    // Aún no se sabe si el usuario es admin sin leerlo, y leerlo bloquea su fila: por el orden de bloqueos
    // (ver `exigir_otro_admin`) los admins se bloquean primero, siempre.
    let admins = repo::bloquear_admins_utilizables(&mut transaccion).await?;
    let actual = repo::buscar_por_id_para_actualizar(&mut transaccion, id).await?.ok_or(ErrorApi::NoEncontrado)?;
    exigir_otro_admin(&admins, &actual)?;
    repo::poner_activo(&mut *transaccion, id, false).await?;
    // Un usuario desactivado no puede seguir liderando un departamento.
    quitar_supervisor_auditado(&mut transaccion, actor_id, &ip, id).await?;
    sesion::cerrar_todas(&mut *transaccion, id).await?;
    let (antes, despues) = (Some(json!({"activo": actual.activo})), Some(json!({"activo": false})));
    registrar_evento(&mut transaccion, actor_id, ip, "usuario_desactivado", id, antes, despues).await?;
    let guardado = repo::buscar_por_id_para_actualizar(&mut transaccion, id).await?.ok_or(ErrorApi::NoEncontrado)?;
    transaccion.commit().await?;
    Ok(UsuarioPublico::from(guardado))
}

/// Reactiva al usuario y audita `usuario_activado`.
pub async fn activar(estado: &EstadoApp, actor_id: u64, ip: Option<String>, id: u64) -> Result<UsuarioPublico, ErrorApi> {
    let mut transaccion = estado.pool.begin().await?;
    let actual = repo::buscar_por_id_para_actualizar(&mut transaccion, id).await?.ok_or(ErrorApi::NoEncontrado)?;
    repo::poner_activo(&mut *transaccion, id, true).await?;
    let (antes, despues) = (Some(json!({"activo": actual.activo})), Some(json!({"activo": true})));
    registrar_evento(&mut transaccion, actor_id, ip, "usuario_activado", id, antes, despues).await?;
    let guardado = repo::buscar_por_id_para_actualizar(&mut transaccion, id).await?.ok_or(ErrorApi::NoEncontrado)?;
    transaccion.commit().await?;
    Ok(UsuarioPublico::from(guardado))
}

/// Quita el bloqueo, reinicia los intentos fallidos y audita `usuario_desbloqueado`.
pub async fn desbloquear(
    estado: &EstadoApp,
    actor_id: u64,
    ip: Option<String>,
    id: u64,
) -> Result<UsuarioPublico, ErrorApi> {
    let mut transaccion = estado.pool.begin().await?;
    let actual = repo::buscar_por_id_para_actualizar(&mut transaccion, id).await?.ok_or(ErrorApi::NoEncontrado)?;
    repo::desbloquear(&mut *transaccion, id).await?;
    let (antes, despues) = (Some(json!({"bloqueado": actual.bloqueado})), Some(json!({"bloqueado": false})));
    registrar_evento(&mut transaccion, actor_id, ip, "usuario_desbloqueado", id, antes, despues).await?;
    let guardado = repo::buscar_por_id_para_actualizar(&mut transaccion, id).await?.ok_or(ErrorApi::NoEncontrado)?;
    transaccion.commit().await?;
    Ok(UsuarioPublico::from(guardado))
}

/// Quién puede asignar una contraseña temporal a quién (spec 3): RRHH a colaborador, supervisor y gerencia;
/// el Admin solo a RRHH. Al Admin nadie se la asigna: su acceso no depende de otra persona.
fn puede_asignar_contrasena_temporal(actor: Rol, objetivo: Rol) -> bool {
    match actor {
        Rol::Rrhh => matches!(objetivo, Rol::Colaborador | Rol::Supervisor | Rol::Gerencia),
        Rol::Admin => objetivo == Rol::Rrhh,
        _ => false,
    }
}

/// Asigna una contraseña temporal (no hay recuperación por correo): el destinatario queda obligado a cambiarla,
/// sin bloqueo ni intentos fallidos, y todas sus sesiones se cierran. Audita `contrasena_temporal_asignada`
/// sin guardar la contraseña. Orden: política de contraseña (y hash, fuera de la transacción para no retener
/// candados mientras la CPU trabaja), luego en la transacción se bloquea la fila del destinatario (404 si no existe)
/// y se comprueba el permiso con su rol ya bloqueado, para que un cambio de rol simultáneo no lo eluda.
pub async fn asignar_contrasena_temporal(
    estado: &EstadoApp,
    actor_id: u64,
    actor_rol: Rol,
    ip: Option<String>,
    id: u64,
    contrasena_temporal: &str,
) -> Result<UsuarioPublico, ErrorApi> {
    if actor_id == id {
        return Err(ErrorApi::Prohibido);
    }
    validar_politica(contrasena_temporal)?;
    let hash = hashear(contrasena_temporal)?;
    let mut transaccion = estado.pool.begin().await?;
    let objetivo = repo::buscar_por_id_para_actualizar(&mut transaccion, id).await?.ok_or(ErrorApi::NoEncontrado)?;
    if !puede_asignar_contrasena_temporal(actor_rol, objetivo.rol) {
        return Err(ErrorApi::Prohibido);
    }
    repo::guardar_contrasena_temporal(&mut *transaccion, id, &hash).await?;
    sesion::cerrar_todas(&mut *transaccion, id).await?;
    registrar_evento(&mut transaccion, actor_id, ip, "contrasena_temporal_asignada", id, None, None).await?;
    let guardado = repo::buscar_por_id_para_actualizar(&mut transaccion, id).await?.ok_or(ErrorApi::NoEncontrado)?;
    transaccion.commit().await?;
    Ok(UsuarioPublico::from(guardado))
}

/// Si el usuario lidera un departamento, lo deja sin supervisor y audita `supervisor_quitado` sobre ese departamento.
async fn quitar_supervisor_auditado(
    conexion: &mut sqlx::MySqlConnection,
    actor_id: u64,
    ip: &Option<String>,
    usuario_id: u64,
) -> Result<(), ErrorApi> {
    let Some(departamento_id) = departamentos::repo::quitar_supervisor(conexion, usuario_id).await? else {
        return Ok(());
    };
    auditoria::registrar(
        conexion,
        EventoAuditoria {
            usuario_id: Some(actor_id),
            en_nombre_de: None,
            accion: "supervisor_quitado",
            entidad: "departamento",
            entidad_id: Some(departamento_id.to_string()),
            valor_anterior: Some(json!({"supervisor_id": usuario_id})),
            valor_nuevo: Some(json!({"supervisor_id": null})),
            ip: ip.clone(),
        },
    )
    .await
}

/// Al cambiar de departamento, devuelve las solicitudes pendientes de la persona (las aprobadas no se tocan).
/// Orden de bloqueo: la fila del usuario ya está bloqueada; luego el departamento anterior; luego las solicitudes.
async fn devolver_pendientes_al_mudarse(
    conexion: &mut sqlx::MySqlConnection,
    actor_id: u64,
    ip: &Option<String>,
    usuario_id: u64,
    departamento_anterior: Option<u64>,
) -> Result<(), ErrorApi> {
    if let Some(departamento_id) = departamento_anterior {
        departamentos::repo::buscar_por_id_para_actualizar(&mut *conexion, departamento_id).await?;
    }
    solicitudes::aprobaciones::devolver_pendientes_de(
        conexion,
        actor_id,
        ip.clone(),
        usuario_id,
        MENSAJE_CAMBIO_DE_DEPARTAMENTO,
    )
    .await?;
    Ok(())
}

/// Registra un evento de auditoría sobre un usuario, hecho por el usuario `actor_id`, dentro de la transacción.
async fn registrar_evento(
    conexion: &mut sqlx::MySqlConnection,
    actor_id: u64,
    ip: Option<String>,
    accion: &str,
    usuario_afectado: u64,
    valor_anterior: Option<Value>,
    valor_nuevo: Option<Value>,
) -> Result<(), ErrorApi> {
    auditoria::registrar(
        conexion,
        EventoAuditoria {
            usuario_id: Some(actor_id),
            en_nombre_de: None,
            accion,
            entidad: "usuario",
            entidad_id: Some(usuario_afectado.to_string()),
            valor_anterior,
            valor_nuevo,
            ip,
        },
    )
    .await
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Tabla completa de la regla de contraseña temporal: solo RRHH -> {colaborador, supervisor, gerencia}
    /// y Admin -> {rrhh}; todo lo demás se rechaza.
    #[test]
    fn quien_puede_asignar_contrasena_temporal() {
        use Rol::*;
        let todos = [Colaborador, Supervisor, Rrhh, Gerencia, Admin];
        for actor in todos {
            for objetivo in todos {
                let esperado = matches!(
                    (actor, objetivo),
                    (Rrhh, Colaborador | Supervisor | Gerencia) | (Admin, Rrhh)
                );
                assert_eq!(puede_asignar_contrasena_temporal(actor, objetivo), esperado, "{actor:?} -> {objetivo:?}");
            }
        }
    }
}
