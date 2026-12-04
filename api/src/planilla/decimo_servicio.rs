//! Patrón Capa de servicio (XIII mes): genera y recalcula el borrador de una partida a partir de lo devengado en sus 8
//! quincenas (el recibo guardado de las cerradas, una estimación para las anteriores a la app). El cierre vive en
//! `cierre`, que comparte el sellado con la quincena. Orden de bloqueo: planilla (`FOR UPDATE`) y luego usuarios por id.

use std::collections::HashMap;

use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde_json::json;

use super::configuracion::ConfiguracionPlanilla;
use super::decimo::{DevengadoQuincena, Partida, calcular_decimo};
use super::dias::dias_pagables;
use super::modelo::{
    NuevaLinea, NuevoRecibo, PersonaPlanilla, PlanillaDetalle, PlanillaFila, SolicitudDecimo, TotalesRecibo,
};
use super::presentacion::armar_detalle;
use super::quincena::Quincena;
use super::redondear_monto;
use super::repo;
use super::servicio::{auditar, conflicto, datos_faltantes, recibo_sin_calcular};
use crate::departamentos::repo as repo_departamentos;
use crate::error::ErrorApi;
use crate::estado::EstadoApp;
use crate::fechas::hoy_en_panama;
use crate::horas_extra::jornada::deducir_tipo_jornada;
use crate::solicitudes::reglas::{HorarioVigencia, con_primer_horario_desde_siempre, horario_en};
use crate::solicitudes::servicio::a_vigencias;
use crate::usuarios::modelo::Usuario;

/// Partida de una planilla del XIII mes; un dato dañado es un error interno.
pub(super) fn partida_de(planilla: &PlanillaFila) -> Result<Partida, ErrorApi> {
    Partida::nueva(i32::from(planilla.anio), planilla.partida.unwrap_or(0)).map_err(|_| {
        ErrorApi::Interno(anyhow::anyhow!("partida de planilla inválida: {:?} {}", planilla.partida, planilla.anio))
    })
}

/// Lo leído una sola vez de la base para calcular a todas las personas de una partida.
struct ContextoPartida {
    partida: Partida,
    quincenas: Vec<Quincena>,
    /// Inicio de la primera quincena de la app, si hay alguna (antes de ella se estima).
    primera_de_la_app: Option<NaiveDate>,
    cerradas: Vec<Quincena>,
    /// Lo devengado por (inicio de quincena cerrada, persona).
    devengados: HashMap<(NaiveDate, u64), Decimal>,
}

/// Lee las quincenas cerradas de la partida y lo que cada persona devengó en ellas.
async fn cargar_contexto(conexion: &mut sqlx::MySqlConnection, partida: Partida) -> Result<ContextoPartida, ErrorApi> {
    let (desde, hasta) = (partida.inicio(), partida.fin());
    Ok(ContextoPartida {
        partida,
        quincenas: partida.quincenas(),
        primera_de_la_app: repo::inicio_de_primera_quincena(&mut *conexion).await?,
        cerradas: repo::quincenas_cerradas_entre(&mut *conexion, desde, hasta).await?,
        devengados: repo::devengado_de_quincenas_cerradas(&mut *conexion, desde, hasta).await?,
    })
}

/// Datos fijos de una persona para valorar sus quincenas.
struct DatosPersona<'a> {
    persona: &'a PersonaPlanilla,
    salario: Decimal,
    horarios: &'a [HorarioVigencia],
    configuracion: &'a ConfiguracionPlanilla,
}

impl ContextoPartida {
    /// Lo devengado por la persona en la quincena: lo del recibo si ya cerró, cero si es de la app y sigue abierta y,
    /// si es anterior a la app, la mitad del salario prorrateada por los días que le tocaba pagar (estimado).
    fn devengado_en(&self, datos: &DatosPersona<'_>, quincena: Quincena) -> DevengadoQuincena {
        if self.primera_de_la_app.is_none_or(|primera| quincena.inicio() < primera) {
            let por_quincena = datos.configuracion.dias_por_quincena;
            let pagables = dias_pagables(quincena, datos.persona.fecha_ingreso, datos.horarios, por_quincena);
            let monto = redondear_monto(datos.salario / Decimal::from(2) * pagables / por_quincena);
            return DevengadoQuincena { quincena, monto, estimado: true };
        }
        let monto = if self.cerradas.contains(&quincena) {
            self.devengados.get(&(quincena.inicio(), datos.persona.id)).copied().unwrap_or_default()
        } else {
            Decimal::ZERO
        };
        DevengadoQuincena { quincena, monto, estimado: false }
    }
}

/// Calcula el recibo de XIII mes de una persona. `None` si no devengó nada (no recibe recibo); sin salario, sin
/// departamento o sin horario sale un recibo en cero con la advertencia, igual que en las quincenas.
async fn recibo_de_persona(
    conexion: &mut sqlx::MySqlConnection,
    persona: &PersonaPlanilla,
    contexto: &ContextoPartida,
    cfg: &ConfiguracionPlanilla,
) -> Result<Option<NuevoRecibo>, ErrorApi> {
    let faltantes = datos_faltantes(persona);
    if !faltantes.is_empty() {
        return Ok(Some(recibo_sin_calcular(persona, faltantes)));
    }
    let (Some(salario), Some(departamento_id)) = (persona.salario_mensual, persona.departamento_id) else {
        return Ok(Some(recibo_sin_calcular(persona, datos_faltantes(persona))));
    };
    let horarios = con_primer_horario_desde_siempre(&a_vigencias(
        &repo_departamentos::horarios_del_departamento(&mut *conexion, departamento_id).await?,
    ));
    let referencia =
        persona.fecha_ingreso.map_or(contexto.partida.inicio(), |ingreso| ingreso.max(contexto.partida.inicio()));
    let Some(horario) = horario_en(&horarios, referencia) else {
        return Ok(Some(recibo_sin_calcular(
            persona,
            vec!["Sin horario en su departamento: no se calculó el recibo."],
        )));
    };
    let configuracion = cfg.con_dias_laborables(horario.dias_laborables.len());
    let datos = DatosPersona { persona, salario, horarios: &horarios, configuracion: &configuracion };
    let devengados: Vec<DevengadoQuincena> =
        contexto.quincenas.iter().map(|q| contexto.devengado_en(&datos, *q)).collect();
    if devengados.iter().map(|devengado| devengado.monto).sum::<Decimal>() <= Decimal::ZERO {
        return Ok(None);
    }
    let calculado = calcular_decimo(contexto.partida, &devengados, cfg);
    let tipo_jornada = deducir_tipo_jornada(horario.entrada, horario.salida).codigo().to_string();
    Ok(Some(NuevoRecibo {
        persona: persona.clone(),
        tipo_jornada: Some(tipo_jornada),
        dias_pagables: Decimal::ZERO,
        totales: TotalesRecibo {
            total_ingresos: calculado.total_ingresos,
            total_descuentos: calculado.total_descuentos,
            base_gravable: calculado.base_gravable,
            css: calculado.css,
            seguro_educativo: calculado.seguro_educativo,
            isr: calculado.isr,
            neto: calculado.neto,
        },
        lineas: calculado
            .lineas
            .into_iter()
            .map(|linea| NuevaLinea { linea, origenes: Vec::new(), quincena_origen: None })
            .collect(),
        advertencias: Vec::new(),
    }))
}

/// Calcula y guarda el recibo de cada persona que entra (quien ingresa después de la partida no entra).
/// Devuelve cuántos recibos guardó y los parámetros con que los calculó.
async fn calcular_y_guardar(
    conexion: &mut sqlx::MySqlConnection,
    planilla_id: u64,
    partida: Partida,
    personas: &[PersonaPlanilla],
) -> Result<(usize, ConfiguracionPlanilla), ErrorApi> {
    let cfg = repo::leer_configuracion(&mut *conexion).await?;
    cfg.validar()?;
    let contexto = cargar_contexto(&mut *conexion, partida).await?;
    let mut guardados = 0;
    for persona in
        personas.iter().filter(|persona| persona.fecha_ingreso.is_none_or(|ingreso| ingreso <= partida.fin()))
    {
        if let Some(recibo) = recibo_de_persona(&mut *conexion, persona, &contexto, &cfg).await? {
            repo::guardar_recibo(&mut *conexion, planilla_id, &recibo).await?;
            guardados += 1;
        }
    }
    Ok((guardados, cfg))
}

/// Rehace todos los recibos de un borrador del XIII mes con lo que hay ahora. La planilla debe estar bloqueada y las
/// personas ya bloqueadas por el que llama. Devuelve cuántos recibos guardó y los parámetros usados.
pub(super) async fn recalcular_borrador(
    conexion: &mut sqlx::MySqlConnection,
    planilla: &PlanillaFila,
    personas: &[PersonaPlanilla],
) -> Result<(usize, ConfiguracionPlanilla), ErrorApi> {
    let partida = partida_de(planilla)?;
    repo::borrar_recibos_de_planilla(&mut *conexion, planilla.id).await?;
    let resultado = calcular_y_guardar(&mut *conexion, planilla.id, partida, personas).await?;
    repo::marcar_recalculada(&mut *conexion, planilla.id).await?;
    Ok(resultado)
}

/// Genera el borrador de una partida del XIII mes: debe haber empezado y no existir ya.
pub async fn generar(
    estado: &EstadoApp,
    actor: &Usuario,
    ip: Option<String>,
    solicitud: SolicitudDecimo,
) -> Result<PlanillaDetalle, ErrorApi> {
    let numero = u8::try_from(solicitud.partida).unwrap_or(0);
    let partida = Partida::nueva(solicitud.anio, numero)?;
    if partida.inicio() > hoy_en_panama() {
        return Err(ErrorApi::Validacion {
            codigo: "partida_futura",
            mensaje: "No se puede generar una partida que todavía no empieza.".into(),
        });
    }
    let mut transaccion = estado.pool.begin().await?;
    let personas = repo::personas_que_entran(&mut transaccion).await?;
    if repo::existe_decimo(&mut transaccion, partida.inicio()).await? {
        return Err(conflicto("ya_existe", "Esa partida del XIII mes ya fue generada."));
    }
    let planilla_id = repo::insertar_decimo(&mut transaccion, partida, actor.id).await?;
    let (recibos, _) = calcular_y_guardar(&mut transaccion, planilla_id, partida, &personas).await?;
    let nuevo = json!({
        "tipo": "decimo", "anio": partida.anio, "partida": partida.numero,
        "inicio": partida.inicio(), "fin": partida.fin(), "recibos": recibos,
    });
    auditar(&mut transaccion, actor, ip, "planilla_generada", planilla_id, (None, Some(nuevo))).await?;
    let planilla = repo::buscar_planilla(&mut transaccion, planilla_id).await?.ok_or(ErrorApi::NoEncontrado)?;
    let detalle = armar_detalle(&mut transaccion, &planilla).await?;
    transaccion.commit().await?;
    Ok(detalle)
}
