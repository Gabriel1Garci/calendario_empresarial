//! Patrón Capa de servicio: reglas de generar y recalcular el borrador de una quincena y de consultarlo (validaciones,
//! bloqueos, transacción y auditoría). Orden de bloqueo: planilla (`FOR UPDATE`) y luego usuarios por id ascendente.
//! Generar no tiene planilla que bloquear: toma primero a los usuarios, así dos generaciones a la vez se turnan.

use serde_json::{Value, json};

use super::calculo::{ClaseLinea, LineaRecibo, TipoLinea, calcular_recibo, concepto_de_ajuste};
use super::configuracion::ConfiguracionPlanilla;
use super::decimo_servicio;
use super::modelo::{
    ConsultaPlanillas, NuevaLinea, NuevoRecibo, PersonaPlanilla, PlanillaDetalle, PlanillaFila, PlanillaResumen,
    Recibo, SolicitudQuincena, TotalesRecibo,
};
use super::presentacion::{armar_detalle, armar_recibo, resumen_de};
use super::quincena::Quincena;
use super::recolector::{AjusteConOrigenes, datos_de_persona};
use super::repo;
use crate::auditoria::{self, EventoAuditoria};
use crate::error::ErrorApi;
use crate::estado::EstadoApp;
use crate::fechas::hoy_en_panama;
use crate::usuarios::modelo::Usuario;

/// Tipo de planilla; cada operación despacha por tipo con un `match`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TipoPlanilla {
    Quincena,
    Decimo,
}

/// Tipo de la planilla; un valor desconocido es un error interno (dato dañado).
pub(super) fn tipo_de(planilla: &PlanillaFila) -> Result<TipoPlanilla, ErrorApi> {
    match planilla.tipo.as_str() {
        "quincena" => Ok(TipoPlanilla::Quincena),
        "decimo" => Ok(TipoPlanilla::Decimo),
        otro => Err(ErrorApi::Interno(anyhow::anyhow!("tipo de planilla desconocido: {otro}"))),
    }
}

/// Verifica que la planilla siga en borrador; si no, 409 `planilla_cerrada`.
pub(super) fn exigir_borrador(planilla: &PlanillaFila, mensaje: &str) -> Result<(), ErrorApi> {
    if planilla.estado != "borrador" {
        return Err(conflicto("planilla_cerrada", mensaje));
    }
    Ok(())
}

/// Error 409 con el código y el mensaje dados.
pub(super) fn conflicto(codigo: &'static str, mensaje: &str) -> ErrorApi {
    ErrorApi::Conflicto { codigo, mensaje: mensaje.into() }
}

/// Registra en la auditoría un evento sobre una planilla, dentro de la transacción.
pub(super) async fn auditar(
    conexion: &mut sqlx::MySqlConnection,
    actor: &Usuario,
    ip: Option<String>,
    accion: &str,
    planilla_id: u64,
    (valor_anterior, valor_nuevo): (Option<Value>, Option<Value>),
) -> Result<(), ErrorApi> {
    auditoria::registrar(
        conexion,
        EventoAuditoria {
            usuario_id: Some(actor.id),
            en_nombre_de: None,
            accion,
            entidad: "planillas",
            entidad_id: Some(planilla_id.to_string()),
            valor_anterior,
            valor_nuevo,
            ip,
        },
    )
    .await
}

/// Líneas con sus orígenes: cada línea toma los de su clase (los de deducciones no tienen); cada ajuste de quincena
/// anterior toma exactamente los suyos (se reconoce por su concepto, único por quincena original y rubro). Un ajuste
/// sin monto (vacaciones y permisos con goce) no sale del cálculo: se agrega aquí como línea en cero antes de las
/// deducciones para guardar sus orígenes.
fn lineas_con_origenes(
    mut lineas: Vec<LineaRecibo>,
    mut origenes: std::collections::HashMap<ClaseLinea, Vec<super::modelo::Origen>>,
    ajustes: Vec<AjusteConOrigenes>,
) -> Vec<NuevaLinea> {
    let mut por_concepto = std::collections::HashMap::new();
    for ajuste in ajustes {
        let concepto = concepto_de_ajuste(&ajuste.ajuste);
        if !lineas.iter().any(|linea| linea.clase == ClaseLinea::Ajuste && linea.concepto == concepto) {
            let posicion = lineas.iter().position(|linea| linea.tipo == TipoLinea::Deduccion).unwrap_or(lineas.len());
            let en_cero = LineaRecibo {
                concepto: concepto.clone(),
                tipo: TipoLinea::Ingreso,
                clase: ClaseLinea::Ajuste,
                cantidad: None,
                monto: rust_decimal::Decimal::ZERO,
                detalle: None,
            };
            lineas.insert(posicion, en_cero);
        }
        por_concepto.insert(concepto, (ajuste.ajuste.quincena_original.etiqueta(), ajuste.origenes));
    }
    lineas
        .into_iter()
        .map(|linea| {
            if linea.clase == ClaseLinea::Ajuste {
                let (etiqueta, origenes) =
                    por_concepto.remove(&linea.concepto).map_or((None, Vec::new()), |(e, o)| (Some(e), o));
                NuevaLinea { linea, origenes, quincena_origen: etiqueta }
            } else {
                NuevaLinea { origenes: origenes.remove(&linea.clase).unwrap_or_default(), linea, quincena_origen: None }
            }
        })
        .collect()
}

/// Motivos por los que no se puede calcular a una persona (sin salario o sin departamento); vacío si puede calcularse.
pub(super) fn datos_faltantes(persona: &PersonaPlanilla) -> Vec<&'static str> {
    let mut faltantes = Vec::new();
    if persona.salario_mensual.is_none() {
        faltantes.push("Sin salario: no se calculó el recibo.");
    }
    if persona.departamento_id.is_none() {
        faltantes.push("Sin departamento: no se calculó el recibo.");
    }
    faltantes
}

/// Calcula el recibo de una persona. Sin salario, sin departamento o sin horario no se calcula: todo en cero y una advertencia.
async fn recibo_de_persona(
    conexion: &mut sqlx::MySqlConnection,
    persona: &PersonaPlanilla,
    q: Quincena,
    cfg: &ConfiguracionPlanilla,
    bonos: Vec<super::calculo::BonoCalculo>,
) -> Result<NuevoRecibo, ErrorApi> {
    let faltantes = datos_faltantes(persona);
    if !faltantes.is_empty() {
        return Ok(recibo_sin_calcular(persona, faltantes));
    }
    let Some(mut recolectado) = datos_de_persona(&mut *conexion, persona, q, cfg).await? else {
        return Ok(recibo_sin_calcular(persona, vec!["Sin horario en su departamento: no se calculó el recibo."]));
    };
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
        lineas: lineas_con_origenes(calculado.lineas, recolectado.origenes, recolectado.ajustes),
        advertencias: recolectado.advertencias,
    })
}

/// Recibo en cero de quien no se pudo calcular, con el motivo como advertencia.
pub(super) fn recibo_sin_calcular(persona: &PersonaPlanilla, motivos: Vec<&str>) -> NuevoRecibo {
    NuevoRecibo {
        persona: persona.clone(),
        tipo_jornada: None,
        dias_pagables: Default::default(),
        totales: TotalesRecibo::default(),
        lineas: Vec::new(),
        advertencias: motivos.into_iter().map(String::from).collect(),
    }
}

/// Calcula y guarda el recibo de cada persona que entra (quien ingresa después del fin de la quincena no entra).
/// Devuelve cuántos recibos guardó y los parámetros con que los calculó.
async fn calcular_y_guardar(
    conexion: &mut sqlx::MySqlConnection,
    planilla_id: u64,
    q: Quincena,
    personas: &[PersonaPlanilla],
) -> Result<(usize, ConfiguracionPlanilla), ErrorApi> {
    let cfg = repo::leer_configuracion(&mut *conexion).await?;
    cfg.validar()?;
    let mut bonos = repo::bonos_por_persona(&mut *conexion, planilla_id).await?;
    let mut guardados = 0;
    for persona in personas.iter().filter(|persona| persona.fecha_ingreso.is_none_or(|ingreso| ingreso <= q.fin())) {
        let recibo =
            recibo_de_persona(&mut *conexion, persona, q, &cfg, bonos.remove(&persona.id).unwrap_or_default()).await?;
        repo::guardar_recibo(&mut *conexion, planilla_id, &recibo).await?;
        guardados += 1;
    }
    Ok((guardados, cfg))
}

/// Rehace todos los recibos de un borrador de quincena (los bonos se conservan) con lo que hay ahora. La planilla
/// debe estar bloqueada y las personas ya bloqueadas por el que llama. Devuelve cuántos recibos guardó y los
/// parámetros usados.
pub(super) async fn recalcular_borrador(
    conexion: &mut sqlx::MySqlConnection,
    planilla: &PlanillaFila,
    personas: &[PersonaPlanilla],
) -> Result<(usize, ConfiguracionPlanilla), ErrorApi> {
    let q = Quincena::de_fecha(planilla.inicio);
    repo::borrar_recibos_de_planilla(&mut *conexion, planilla.id).await?;
    let resultado = calcular_y_guardar(&mut *conexion, planilla.id, q, personas).await?;
    repo::marcar_recalculada(&mut *conexion, planilla.id).await?;
    Ok(resultado)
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
            return Err(conflicto(
                "no_es_la_siguiente",
                "Solo se puede generar la quincena siguiente a la última cerrada.",
            ));
        }
    }
    let planilla_id = repo::insertar_quincena(&mut transaccion, q, actor.id).await?;
    let (recibos, _) = calcular_y_guardar(&mut transaccion, planilla_id, q, &personas).await?;
    let nuevo = json!({"tipo": "quincena", "inicio": q.inicio(), "fin": q.fin(), "recibos": recibos});
    auditar(&mut transaccion, actor, ip, "planilla_generada", planilla_id, (None, Some(nuevo))).await?;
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
    let planilla =
        repo::buscar_planilla_para_actualizar(&mut transaccion, planilla_id).await?.ok_or(ErrorApi::NoEncontrado)?;
    exigir_borrador(&planilla, "La planilla ya está cerrada y no se puede recalcular.")?;
    let recibos = match tipo_de(&planilla)? {
        TipoPlanilla::Quincena => {
            let personas = repo::personas_que_entran(&mut transaccion).await?;
            recalcular_borrador(&mut transaccion, &planilla, &personas).await?.0
        }
        TipoPlanilla::Decimo => {
            let personas = repo::personas_que_entran(&mut transaccion).await?;
            decimo_servicio::recalcular_borrador(&mut transaccion, &planilla, &personas).await?.0
        }
    };
    let nuevo = json!({"tipo": planilla.tipo, "inicio": planilla.inicio, "fin": planilla.fin, "recibos": recibos});
    auditar(&mut transaccion, actor, ip, "planilla_recalculada", planilla_id, (None, Some(nuevo))).await?;
    let detalle = armar_detalle(&mut transaccion, &planilla).await?;
    transaccion.commit().await?;
    Ok(detalle)
}

/// Planillas del tipo pedido (o todas), las más recientes primero.
pub async fn listar(estado: &EstadoApp, consulta: ConsultaPlanillas) -> Result<Vec<PlanillaResumen>, ErrorApi> {
    if let Some(tipo) = consulta.tipo.as_deref() {
        if tipo != "quincena" && tipo != "decimo" {
            return Err(ErrorApi::Validacion {
                codigo: "tipo_invalido",
                mensaje: "El tipo debe ser quincena o decimo.".into(),
            });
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
