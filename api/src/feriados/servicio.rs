//! Patrón Capa de servicio: reglas de los feriados (validación, transacción y auditoría).
//! Las rutas llaman a este módulo y este módulo llama al repositorio.

use chrono::Datelike;
use serde_json::Value;

use crate::auditoria;
use crate::error::ErrorApi;
use crate::estado::EstadoApp;
use crate::fechas::hoy_en_panama;
use crate::feriados::modelo::{DatosFeriado, Feriado};
use crate::feriados::repo;
use crate::validacion::validar_texto;

const ANIO_MINIMO: i32 = 2000;
const ANIO_MAXIMO: i32 = 2100;

/// Nombre del feriado: 1 a 80 caracteres tras `trim`.
fn validar_nombre(nombre: &str) -> Result<String, ErrorApi> {
    validar_texto(nombre, 80, "nombre_invalido", "El nombre debe tener entre 1 y 80 caracteres.")
}

/// Lista los feriados del año (por defecto el actual de Panamá); quien no es RRHH solo ve los activos.
pub async fn listar(estado: &EstadoApp, anio: Option<i32>, es_rrhh: bool) -> Result<Vec<Feriado>, ErrorApi> {
    let anio = anio.unwrap_or_else(|| hoy_en_panama().year());
    if !(ANIO_MINIMO..=ANIO_MAXIMO).contains(&anio) {
        return Err(ErrorApi::Validacion {
            codigo: "anio_invalido",
            mensaje: format!("El año debe estar entre {ANIO_MINIMO} y {ANIO_MAXIMO}."),
        });
    }
    repo::listar_por_anio(&estado.pool, anio, !es_rrhh).await
}

/// Crea un feriado; audita `feriado_creado`.
pub async fn crear(
    estado: &EstadoApp,
    actor_id: u64,
    ip: Option<String>,
    datos: DatosFeriado,
) -> Result<Feriado, ErrorApi> {
    let nombre = validar_nombre(&datos.nombre)?;
    let mut transaccion = estado.pool.begin().await?;
    let id = repo::insertar(&mut *transaccion, datos.fecha, &nombre, datos.activo).await?;
    let creado = repo::buscar_por_id(&mut *transaccion, id).await?.ok_or(ErrorApi::NoEncontrado)?;
    let valor = serde_json::to_value(&creado).unwrap_or(Value::Null);
    auditoria::registrar_creacion(&mut transaccion, actor_id, ip, "feriado_creado", "feriado", id.to_string(), valor)
        .await?;
    transaccion.commit().await?;
    Ok(creado)
}

/// Reemplaza por completo un feriado; audita `feriado_editado` con lo que cambió.
pub async fn editar(
    estado: &EstadoApp,
    actor_id: u64,
    ip: Option<String>,
    id: u64,
    datos: DatosFeriado,
) -> Result<Feriado, ErrorApi> {
    let nombre = validar_nombre(&datos.nombre)?;
    let mut transaccion = estado.pool.begin().await?;
    let anterior = repo::buscar_por_id_para_actualizar(&mut transaccion, id).await?.ok_or(ErrorApi::NoEncontrado)?;
    repo::actualizar(&mut *transaccion, id, datos.fecha, &nombre, datos.activo).await?;
    let guardado = repo::buscar_por_id(&mut *transaccion, id).await?.ok_or(ErrorApi::NoEncontrado)?;
    let antes = serde_json::to_value(&anterior).unwrap_or(Value::Null);
    let despues = serde_json::to_value(&guardado).unwrap_or(Value::Null);
    auditoria::registrar_cambios(
        &mut transaccion,
        actor_id,
        ip,
        "feriado_editado",
        "feriado",
        id.to_string(),
        &antes,
        &despues,
    )
    .await?;
    transaccion.commit().await?;
    Ok(guardado)
}
