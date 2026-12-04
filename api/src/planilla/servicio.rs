//! Patrón Capa de servicio: reglas de generar y recalcular el borrador de una quincena y de consultarlo (validaciones,
//! bloqueos, transacción y auditoría). Orden de bloqueo: planilla (`FOR UPDATE`) y luego usuarios por id ascendente.
//! Generar no tiene planilla que bloquear: toma primero a los usuarios, así dos generaciones a la vez se turnan.

use serde_json::{json, Value};

use super::calculo::{calcular_recibo, ClaseLinea, LineaRecibo};
use super::configuracion::ConfiguracionPlanilla;
use super::modelo::{
    ConsultaPlanillas, NuevaLinea, NuevoRecibo, PersonaPlanilla, PlanillaDetalle, PlanillaResumen, Recibo, SolicitudQuincena,
    TotalesRecibo,
};
use super::presentacion::{armar_detalle, armar_recibo, resumen_de};
use super::quincena::Quincena;
use super::recolector::datos_de_persona;
use super::repo;
use crate::auditoria::{self, EventoAuditoria};
use crate::error::ErrorApi;
use crate::estado::EstadoApp;
use crate::fechas::hoy_en_panama;
use crate::usuarios::modelo::Usuario;

/// Error 409 con el código y el mensaje dados.
fn conflicto(codigo: &'static str, mensaje: &str) -> ErrorApi {
    ErrorApi::Conflicto { codigo, mensaje: mensaje.into() }
}

/// Registra en la auditoría un evento sobre una planilla, dentro de la transacción.
async fn auditar(
    conexion: &mut sqlx::MySqlConnection,
    actor: &Usuario,
    ip: Option<String>,
    accion: &str,
    planilla_id: u64,
    valor_nuevo: Value,
) -> Result<(), ErrorApi> {
    auditoria::registrar(
        conexion,
        EventoAuditoria {
            usuario_id: Some(actor.id),
            en_nombre_de: None,
            accion,
            entidad: "planillas",
            entidad_id: Some(planilla_id.to_string()),
            valor_anterior: None,
            valor_nuevo: Some(valor_nuevo),
            ip,
        },
    )
    .await
}

/// Líneas con sus orígenes: cada línea toma los de su clase (los de ajustes y deducciones no tienen).
fn lineas_con_origenes(
    lineas: Vec<LineaRecibo>,
    mut origenes: std::collections::HashMap<ClaseLinea, Vec<super::modelo::Origen>>,
) -> Vec<NuevaLinea> {
    lineas
        .into_iter()
        .map(|linea| NuevaLinea { origenes: origenes.remove(&linea.clase).unwrap_or_default(), linea })
        .collect()
}

/// Calcula el recibo de una persona. Sin salario o sin departamento no se calcula: todo en cero y una advertencia.
async fn recibo_de_persona(
    conexion: &mut sqlx::MySqlConnection,
    persona: &PersonaPlanilla,
    q: Quincena,
    cfg: &ConfiguracionPlanilla,
    bonos: Vec<super::calculo::BonoCalculo>,
) -> Result<NuevoRecibo, ErrorApi> {
    let mut faltantes = Vec::new();
    if persona.salario_mensual.is_none() {
        faltantes.push("Sin salario: no se calculó el recibo.");
    }
    if persona.departamento_id.is_none() {
        faltantes.push("Sin departamento: no se calculó el recibo.");
    }
    if !faltantes.is_empty() {
        return Ok(NuevoRecibo {
            persona: persona.clone(),
            tipo_jornada: None,
            dias_pagables: Default::default(),
            totales: TotalesRecibo::default(),
            lineas: Vec::new(),
            advertencias: faltantes.into_iter().map(String::from).collect(),
        });
    }
    let mut recolectado = datos_de_persona(&mut *conexion, persona, q, cfg).await?;
    recolectado.datos.bonos = bonos;
    let calculado = calcular_recibo(q, &recolectado.datos, &recolectado.configuracion)?;
    Ok(NuevoRecibo {
        persona: persona.clone(),
        tipo_jornada: Some(recolectado.tipo_jornada.to_string()),
        dias_pagables: recolectado.datos.dias_pagables,
        totales: TotalesRecibo {
            total_ingresos: calculado.total_ingresos,
            total_descuentos: calculado.total_descuentos,
            base_gravable: calculado.base_gravable,
            css: calculado.css,
            seguro_educativo: calculado.seguro_educativo,
            isr: calculado.isr,
            neto: calculado.neto,
        },
        lineas: lineas_con_origenes(calculado.lineas, recolectado.origenes),
        advertencias: recolectado.advertencias,
    })
}

/// Calcula y guarda el recibo de cada persona que entra (quien ingresa después del fin de la quincena no entra).
/// Devuelve cuántos recibos guardó.
async fn calcular_y_guardar(
    conexion: &mut sqlx::MySqlConnection,
    planilla_id: u64,
    q: Quincena,
    personas: &[PersonaPlanilla],
) -> Result<usize, ErrorApi> {
    let cfg = repo::leer_configuracion(&mut *conexion).await?;
    cfg.validar()?;
    let mut bonos = repo::bonos_por_persona(&mut *conexion, planilla_id).await?;
    let mut guardados = 0;
    for persona in personas.iter().filter(|persona| persona.fecha_ingreso.is_none_or(|ingreso| ingreso <= q.fin())) {
        let recibo = recibo_de_persona(&mut *conexion, persona, q, &cfg, bonos.remove(&persona.id).unwrap_or_default()).await?;
        repo::guardar_recibo(&mut *conexion, planilla_id, &recibo).await?;
        guardados += 1;
    }
    Ok(guardados)
}

/// Genera el borrador de una quincena: debe ser pasada o en curso, no haber otro borrador y ser la siguiente a la
/// última cerrada (la primera que se genera es libre).
pub async fn generar(
    estado: &EstadoApp,
    actor: &Usuario,
    ip: Option<String>,
    solicitud: SolicitudQuincena,
) -> Result<PlanillaDetalle, ErrorApi> {
    let q = Quincena::nueva(solicitud.anio, solicitud.mes, solicitud.mitad)?;
    if q.inicio() > hoy_en_panama() {
        return Err(ErrorApi::Validacion {
            codigo: "quincena_futura",
            mensaje: "No se puede generar una quincena que todavía no empieza.".into(),
        });
    }
    let mut transaccion = estado.pool.begin().await?;
    let personas = repo::personas_que_entran(&mut transaccion).await?;
    if repo::hay_quincena_en_borrador(&mut transaccion).await? {
        return Err(conflicto("ya_hay_borrador", "Ya hay una quincena en borrador: ciérrala antes de generar otra."));
    }
    if repo::existe_quincena(&mut transaccion, q.inicio()).await? {
        return Err(conflicto("ya_existe", "Esa quincena ya fue generada."));
    }
    if let Some(ultima) = repo::inicio_de_ultima_cerrada(&mut transaccion).await? {
        if q != Quincena::de_fecha(ultima).siguiente() {
            return Err(conflicto("no_es_la_siguiente", "Solo se puede generar la quincena siguiente a la última cerrada."));
        }
    }
    let planilla_id = repo::insertar_quincena(&mut transaccion, q, actor.id).await?;
    let recibos = calcular_y_guardar(&mut transaccion, planilla_id, q, &personas).await?;
    let nuevo = json!({"tipo": "quincena", "inicio": q.inicio(), "fin": q.fin(), "recibos": recibos});
    auditar(&mut transaccion, actor, ip, "planilla_generada", planilla_id, nuevo).await?;
    let planilla = repo::buscar_planilla(&mut transaccion, planilla_id).await?.ok_or(ErrorApi::NoEncontrado)?;
    let detalle = armar_detalle(&mut transaccion, &planilla).await?;
    transaccion.commit().await?;
    Ok(detalle)
}

/// Recalcula el borrador con los registros, salarios y horarios de ahora; los bonos se conservan.
pub async fn recalcular(
    estado: &EstadoApp,
    actor: &Usuario,
    ip: Option<String>,
    planilla_id: u64,
) -> Result<PlanillaDetalle, ErrorApi> {
    let mut transaccion = estado.pool.begin().await?;
    let planilla = repo::buscar_planilla_para_actualizar(&mut transaccion, planilla_id).await?.ok_or(ErrorApi::NoEncontrado)?;
    if planilla.estado != "borrador" {
        return Err(conflicto("planilla_cerrada", "La planilla ya está cerrada y no se puede recalcular."));
    }
    let q = Quincena::de_fecha(planilla.inicio);
    let personas = repo::personas_que_entran(&mut transaccion).await?;
    repo::borrar_recibos_de_planilla(&mut transaccion, planilla_id).await?;
    let recibos = calcular_y_guardar(&mut transaccion, planilla_id, q, &personas).await?;
    repo::marcar_recalculada(&mut transaccion, planilla_id).await?;
    let nuevo = json!({"tipo": planilla.tipo, "inicio": planilla.inicio, "fin": planilla.fin, "recibos": recibos});
    auditar(&mut transaccion, actor, ip, "planilla_recalculada", planilla_id, nuevo).await?;
    let detalle = armar_detalle(&mut transaccion, &planilla).await?;
    transaccion.commit().await?;
    Ok(detalle)
}

/// Planillas del tipo pedido (o todas), las más recientes primero.
pub async fn listar(estado: &EstadoApp, consulta: ConsultaPlanillas) -> Result<Vec<PlanillaResumen>, ErrorApi> {
    if let Some(tipo) = consulta.tipo.as_deref() {
        if tipo != "quincena" && tipo != "decimo" {
            return Err(ErrorApi::Validacion { codigo: "tipo_invalido", mensaje: "El tipo debe ser quincena o decimo.".into() });
        }
    }
    let mut conexion = estado.pool.acquire().await?;
    let filas = repo::listar_planillas(&mut conexion, consulta.tipo.as_deref()).await?;
    Ok(filas.iter().map(resumen_de).collect())
}

/// Detalle de una planilla.
pub async fn detalle(estado: &EstadoApp, planilla_id: u64) -> Result<PlanillaDetalle, ErrorApi> {
    let mut conexion = estado.pool.acquire().await?;
    let planilla = repo::buscar_planilla(&mut conexion, planilla_id).await?.ok_or(ErrorApi::NoEncontrado)?;
    armar_detalle(&mut conexion, &planilla).await
}

/// Recibo de una persona en una planilla.
pub async fn recibo(estado: &EstadoApp, planilla_id: u64, persona_id: u64) -> Result<Recibo, ErrorApi> {
    let mut conexion = estado.pool.acquire().await?;
    let planilla = repo::buscar_planilla(&mut conexion, planilla_id).await?.ok_or(ErrorApi::NoEncontrado)?;
    armar_recibo(&mut conexion, &planilla, persona_id).await
}
