//! Patrón Capa de servicio: reglas de los catálogos y de los recargos (validación, transacción y auditoría).
//! Las rutas llaman a este módulo y este módulo llama al repositorio.

use rust_decimal::Decimal;
use serde_json::{Map, Value};

use crate::auditoria;
use crate::catalogos::modelo::{DatosEmpresa, DatosMotivo, DatosTipoPermiso, MotivoIncidencia, TipoPermiso};
use crate::catalogos::recargos::validar_configuracion_recargos;
use crate::catalogos::repo;
use crate::error::ErrorApi;
use crate::estado::EstadoApp;
use crate::horas_extra::ConfiguracionRecargos;
use crate::planilla::repo as planilla_repo;
use crate::planilla::ConfiguracionPlanilla;
use crate::validacion::validar_texto;

/// Nombre de un catálogo: 1 a 80 caracteres tras `trim`.
fn validar_nombre(nombre: &str) -> Result<String, ErrorApi> {
    validar_texto(nombre, 80, "nombre_invalido", "El nombre debe tener entre 1 y 80 caracteres.")
}

/// Convierte una fila en JSON para auditar.
fn a_json<T: serde::Serialize>(fila: &T) -> Value {
    serde_json::to_value(fila).unwrap_or(Value::Null)
}

// ---------- Tipos de permiso ----------

/// Lista los tipos de permiso por nombre; quien no es RRHH solo ve los activos.
pub async fn listar_tipos(estado: &EstadoApp, es_rrhh: bool) -> Result<Vec<TipoPermiso>, ErrorApi> {
    repo::listar_tipos(&estado.pool, !es_rrhh).await
}

/// Crea un tipo de permiso; audita `tipo_permiso_creado`.
pub async fn crear_tipo(
    estado: &EstadoApp,
    actor_id: u64,
    ip: Option<String>,
    datos: DatosTipoPermiso,
) -> Result<TipoPermiso, ErrorApi> {
    let nombre = validar_nombre(&datos.nombre)?;
    let mut transaccion = estado.pool.begin().await?;
    let id = repo::insertar_tipo(&mut *transaccion, &nombre, datos.con_goce_por_defecto, datos.activo).await?;
    let creado = repo::buscar_tipo(&mut *transaccion, id).await?.ok_or(ErrorApi::NoEncontrado)?;
    let accion = "tipo_permiso_creado";
    auditoria::registrar_creacion(&mut transaccion, actor_id, ip, accion, "tipo_permiso", id.to_string(), a_json(&creado))
        .await?;
    transaccion.commit().await?;
    Ok(creado)
}

/// Reemplaza un tipo de permiso; audita `tipo_permiso_editado` con lo que cambió.
pub async fn editar_tipo(
    estado: &EstadoApp,
    actor_id: u64,
    ip: Option<String>,
    id: u64,
    datos: DatosTipoPermiso,
) -> Result<TipoPermiso, ErrorApi> {
    let nombre = validar_nombre(&datos.nombre)?;
    let mut transaccion = estado.pool.begin().await?;
    let anterior = repo::buscar_tipo_para_actualizar(&mut transaccion, id).await?.ok_or(ErrorApi::NoEncontrado)?;
    repo::actualizar_tipo(&mut *transaccion, id, &nombre, datos.con_goce_por_defecto, datos.activo).await?;
    let guardado = repo::buscar_tipo(&mut *transaccion, id).await?.ok_or(ErrorApi::NoEncontrado)?;
    let accion = "tipo_permiso_editado";
    let (antes, despues) = (a_json(&anterior), a_json(&guardado));
    auditoria::registrar_cambios(&mut transaccion, actor_id, ip, accion, "tipo_permiso", id.to_string(), &antes, &despues)
        .await?;
    transaccion.commit().await?;
    Ok(guardado)
}

// ---------- Motivos de incidencia ----------

/// Lista los motivos por nombre; quien no es RRHH solo ve los activos.
pub async fn listar_motivos(estado: &EstadoApp, es_rrhh: bool) -> Result<Vec<MotivoIncidencia>, ErrorApi> {
    repo::listar_motivos(&estado.pool, !es_rrhh).await
}

/// Crea un motivo de incidencia; audita `motivo_creado`.
pub async fn crear_motivo(
    estado: &EstadoApp,
    actor_id: u64,
    ip: Option<String>,
    datos: DatosMotivo,
) -> Result<MotivoIncidencia, ErrorApi> {
    let nombre = validar_nombre(&datos.nombre)?;
    let mut transaccion = estado.pool.begin().await?;
    let id = repo::insertar_motivo(&mut *transaccion, &nombre, datos.activo).await?;
    let creado = repo::buscar_motivo(&mut *transaccion, id).await?.ok_or(ErrorApi::NoEncontrado)?;
    let accion = "motivo_creado";
    let entidad = "motivo_incidencia";
    auditoria::registrar_creacion(&mut transaccion, actor_id, ip, accion, entidad, id.to_string(), a_json(&creado))
        .await?;
    transaccion.commit().await?;
    Ok(creado)
}

/// Reemplaza un motivo; audita `motivo_editado` con lo que cambió.
pub async fn editar_motivo(
    estado: &EstadoApp,
    actor_id: u64,
    ip: Option<String>,
    id: u64,
    datos: DatosMotivo,
) -> Result<MotivoIncidencia, ErrorApi> {
    let nombre = validar_nombre(&datos.nombre)?;
    let mut transaccion = estado.pool.begin().await?;
    let anterior = repo::buscar_motivo_para_actualizar(&mut transaccion, id).await?.ok_or(ErrorApi::NoEncontrado)?;
    repo::actualizar_motivo(&mut *transaccion, id, &nombre, datos.activo).await?;
    let guardado = repo::buscar_motivo(&mut *transaccion, id).await?.ok_or(ErrorApi::NoEncontrado)?;
    let accion = "motivo_editado";
    let entidad = "motivo_incidencia";
    let (antes, despues) = (a_json(&anterior), a_json(&guardado));
    auditoria::registrar_cambios(&mut transaccion, actor_id, ip, accion, entidad, id.to_string(), &antes, &despues)
        .await?;
    transaccion.commit().await?;
    Ok(guardado)
}

// ---------- Recargos de horas extra ----------

/// Campos de recargos que cambiaron de verdad, como (antes, después) en JSON.
/// Se comparan como números normalizados ("1.5" y "1.50" son iguales) pero se muestran tal como se guardaron.
/// Si no cambió nada, ambos objetos quedan vacíos y `registrar_cambios` no registra evento.
fn cambios_de_recargos(anteriores: &ConfiguracionRecargos, nuevos: &ConfiguracionRecargos) -> (Value, Value) {
    cambios_entre_json(&a_json(anteriores), &a_json(nuevos))
}

/// Igual que `cambios_de_recargos`, sobre dos objetos JSON cualquiera (también sirve para los parámetros de planilla).
fn cambios_entre_json(viejo: &Value, nuevo: &Value) -> (Value, Value) {
    let (mut antes, mut despues) = (Map::new(), Map::new());
    if let (Some(viejos), Some(actuales)) = (viejo.as_object(), nuevo.as_object()) {
        for (campo, valor_nuevo) in actuales {
            let valor_viejo = viejos.get(campo).unwrap_or(&Value::Null);
            if normalizado(valor_viejo) != normalizado(valor_nuevo) {
                antes.insert(campo.clone(), valor_viejo.clone());
                despues.insert(campo.clone(), valor_nuevo.clone());
            }
        }
    }
    (Value::Object(antes), Value::Object(despues))
}

/// Si el valor es un número en texto, lo devuelve sin ceros finales ("1.50" -> "1.5"); si no, tal cual.
fn normalizado(valor: &Value) -> Value {
    match valor.as_str().and_then(|texto| texto.parse::<Decimal>().ok()) {
        Some(numero) => Value::String(numero.normalize().to_string()),
        None => valor.clone(),
    }
}

/// Devuelve los recargos vigentes (los de fábrica si RRHH nunca los cambió).
pub async fn leer_recargos(estado: &EstadoApp) -> Result<ConfiguracionRecargos, ErrorApi> {
    repo::leer_recargos(&estado.pool).await
}

/// Valida y guarda los recargos; audita `recargos_cambiados` con los campos que cambiaron.
pub async fn guardar_recargos(
    estado: &EstadoApp,
    actor_id: u64,
    ip: Option<String>,
    nuevos: ConfiguracionRecargos,
) -> Result<ConfiguracionRecargos, ErrorApi> {
    validar_configuracion_recargos(&nuevos)?;
    let mut transaccion = estado.pool.begin().await?;
    let anteriores = repo::leer_recargos_para_actualizar(&mut transaccion).await?;
    repo::guardar_recargos(&mut transaccion, &nuevos).await?;
    let (antes, despues) = cambios_de_recargos(&anteriores, &nuevos);
    let entidad_id = repo::CLAVE_RECARGOS.to_string();
    auditoria::registrar_cambios(
        &mut transaccion,
        actor_id,
        ip,
        "recargos_cambiados",
        "configuracion",
        entidad_id,
        &antes,
        &despues,
    )
    .await?;
    transaccion.commit().await?;
    Ok(nuevos)
}

// ---------- Parámetros de la planilla ----------

/// Devuelve el nombre de la empresa (de los parámetros de planilla), sin espacios sobrantes; puede ser vacío.
pub async fn leer_datos_empresa(estado: &EstadoApp) -> Result<DatosEmpresa, ErrorApi> {
    let configuracion = planilla_repo::leer_configuracion(&estado.pool).await?;
    Ok(DatosEmpresa { nombre: configuracion.empresa_nombre.trim().to_string() })
}

/// Devuelve los parámetros de la planilla vigentes (los de fábrica si RRHH nunca los cambió).
pub async fn leer_parametros_planilla(estado: &EstadoApp) -> Result<ConfiguracionPlanilla, ErrorApi> {
    planilla_repo::leer_configuracion(&estado.pool).await
}

/// Valida y guarda los parámetros de la planilla; audita `parametros_planilla_cambiados` con los campos que cambiaron.
/// Las planillas ya cerradas no cambian: llevan su propia copia.
pub async fn guardar_parametros_planilla(
    estado: &EstadoApp,
    actor_id: u64,
    ip: Option<String>,
    nuevos: ConfiguracionPlanilla,
) -> Result<ConfiguracionPlanilla, ErrorApi> {
    nuevos.validar()?;
    let mut transaccion = estado.pool.begin().await?;
    let anteriores = planilla_repo::leer_configuracion_para_actualizar(&mut transaccion).await?;
    planilla_repo::guardar_configuracion(&mut transaccion, &nuevos).await?;
    let (antes, despues) = cambios_entre_json(&a_json(&anteriores), &a_json(&nuevos));
    auditoria::registrar_cambios(
        &mut transaccion,
        actor_id,
        ip,
        "parametros_planilla_cambiados",
        "configuracion",
        planilla_repo::CLAVE_CONFIGURACION.to_string(),
        &antes,
        &despues,
    )
    .await?;
    transaccion.commit().await?;
    Ok(nuevos)
}
