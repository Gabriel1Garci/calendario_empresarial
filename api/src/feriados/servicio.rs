//! Patrón Capa de servicio: reglas de los feriados (validación, transacción y auditoría).
//! Las rutas llaman a este módulo y este módulo llama al repositorio.

use chrono::{Datelike, Duration, NaiveDate};
use serde_json::Value;

use crate::auditoria;
use crate::error::ErrorApi;
use crate::estado::EstadoApp;
use crate::fechas::hoy_en_panama;
use crate::feriados::modelo::{DatosEdicionFeriado, DatosFeriado, Feriado};
use crate::feriados::reglas::fecha_del_choque;
use crate::feriados::repo;
use crate::validacion::validar_texto;

const ANIO_MINIMO: i32 = 2000;
const ANIO_MAXIMO: i32 = 2100;
const MAXIMO_DIAS_DEL_RANGO: i64 = 31;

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

/// Días del rango pedido (un solo día si no hay `fecha_fin`); `rango_invalido` si va al revés o pasa de 31 días.
fn dias_del_rango(fecha: NaiveDate, fecha_fin: Option<NaiveDate>) -> Result<Vec<NaiveDate>, ErrorApi> {
    let fin = fecha_fin.unwrap_or(fecha);
    let total = (fin - fecha).num_days() + 1;
    if !(1..=MAXIMO_DIAS_DEL_RANGO).contains(&total) {
        return Err(ErrorApi::Validacion {
            codigo: "rango_invalido",
            mensaje: format!("El rango debe ir de Desde a Hasta y ser de {MAXIMO_DIAS_DEL_RANGO} días como máximo."),
        });
    }
    Ok((0..total).map(|dia| fecha + Duration::days(dia)).collect())
}

/// Un feriado recurrente no puede ser del 29 de febrero (no existe todos los años).
fn validar_recurrencia(fecha: NaiveDate, recurrente: bool) -> Result<(), ErrorApi> {
    if recurrente && fecha.month() == 2 && fecha.day() == 29 {
        return Err(ErrorApi::Validacion {
            codigo: "recurrente_29_febrero",
            mensaje: "Un feriado del 29 de febrero no puede repetirse cada año.".into(),
        });
    }
    Ok(())
}

/// 409 `feriado_duplicado` si la fecha choca con alguna fila (activa o no) distinta de `ignorar_id`.
fn verificar_sin_choque(
    existentes: &[(u64, NaiveDate, bool)],
    fecha: NaiveDate,
    recurrente: bool,
    ignorar_id: Option<u64>,
) -> Result<(), ErrorApi> {
    let fecha_del_choque = existentes
        .iter()
        .filter(|(id, _, _)| Some(*id) != ignorar_id)
        .find_map(|(_, guardada, es_recurrente)| fecha_del_choque((fecha, recurrente), (*guardada, *es_recurrente)));
    if let Some(ocupada) = fecha_del_choque {
        return Err(ErrorApi::Conflicto {
            codigo: "feriado_duplicado",
            mensaje: format!("Ya hay un feriado el {}.", ocupada.format("%d/%m/%Y")),
        });
    }
    Ok(())
}

/// Crea un feriado por cada día del rango, todo o nada; audita `feriado_creado` por cada uno.
pub async fn crear(
    estado: &EstadoApp,
    actor_id: u64,
    ip: Option<String>,
    datos: DatosFeriado,
) -> Result<Vec<Feriado>, ErrorApi> {
    let nombre = validar_nombre(&datos.nombre)?;
    let dias = dias_del_rango(datos.fecha, datos.fecha_fin)?;
    for dia in &dias {
        validar_recurrencia(*dia, datos.recurrente)?;
    }
    let mut transaccion = estado.pool.begin().await?;
    let existentes = repo::fechas_para_validar_choques(&mut transaccion).await?;
    for dia in &dias {
        verificar_sin_choque(&existentes, *dia, datos.recurrente, None)?;
    }
    let mut creados = Vec::with_capacity(dias.len());
    for dia in dias {
        let id = repo::insertar(&mut *transaccion, dia, &nombre, datos.activo, datos.recurrente).await?;
        let creado = repo::buscar_por_id(&mut *transaccion, id).await?.ok_or(ErrorApi::NoEncontrado)?;
        let valor = serde_json::to_value(&creado).unwrap_or(Value::Null);
        auditoria::registrar_creacion(
            &mut transaccion,
            actor_id,
            ip.clone(),
            "feriado_creado",
            "feriado",
            id.to_string(),
            valor,
        )
        .await?;
        creados.push(creado);
    }
    transaccion.commit().await?;
    Ok(creados)
}

/// Reemplaza por completo un feriado; audita `feriado_editado` con lo que cambió.
pub async fn editar(
    estado: &EstadoApp,
    actor_id: u64,
    ip: Option<String>,
    id: u64,
    datos: DatosEdicionFeriado,
) -> Result<Feriado, ErrorApi> {
    let nombre = validar_nombre(&datos.nombre)?;
    validar_recurrencia(datos.fecha, datos.recurrente)?;
    let mut transaccion = estado.pool.begin().await?;
    let anterior = repo::buscar_por_id_para_actualizar(&mut transaccion, id).await?.ok_or(ErrorApi::NoEncontrado)?;
    // La web envía la fecha proyectada: un recurrente que sigue siéndolo conserva su año original.
    let fecha = if datos.recurrente && anterior.recurrente {
        NaiveDate::from_ymd_opt(anterior.fecha.year(), datos.fecha.month(), datos.fecha.day())
            .ok_or(ErrorApi::NoEncontrado)?
    } else {
        datos.fecha
    };
    let existentes = repo::fechas_para_validar_choques(&mut transaccion).await?;
    verificar_sin_choque(&existentes, fecha, datos.recurrente, Some(id))?;
    repo::actualizar(&mut *transaccion, id, fecha, &nombre, datos.activo, datos.recurrente).await?;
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
