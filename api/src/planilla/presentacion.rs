//! Patrón Ensamblador de DTO: arma lo que ve el cliente (lista, detalle de la planilla y recibo de una persona) a
//! partir de las filas guardadas. No recalcula nada: todo sale de los valores del recibo. No depende de `servicio`.

use std::collections::{BTreeMap, HashMap};

use rust_decimal::Decimal;
use serde_json::Value;

use super::configuracion::ConfiguracionPlanilla;
use super::decimo_servicio::partida_de;
use super::modelo::{
    AvisosPlanilla, BonoPublico, EmpresaRecibo, LineaFila, LineaPublica, Origen, OrigenFila, OrigenesPublicos,
    PersonaCopiada, PersonaDeRecibo, PlanillaDetalle, PlanillaFila, PlanillaResumen, Recibo, ReciboFila, ReciboResumen,
    TipoRegistro, TotalesPlanilla,
};
use super::repo;
use crate::error::ErrorApi;
use crate::incidencias::modelo::PersonaResumen;

/// Planilla resumida para las listas y para el recibo.
pub fn resumen_de(planilla: &PlanillaFila) -> PlanillaResumen {
    PlanillaResumen {
        id: planilla.id,
        tipo: planilla.tipo.clone(),
        etiqueta: planilla.etiqueta(),
        inicio: planilla.inicio,
        fin: planilla.fin,
        estado: planilla.estado.clone(),
    }
}

/// Advertencias guardadas como texto JSON.
fn advertencias_de(texto: &str) -> Result<Vec<String>, ErrorApi> {
    serde_json::from_str(texto)
        .map_err(|error| ErrorApi::Interno(anyhow::anyhow!("advertencias guardadas inválidas: {error}")))
}

/// Detalle de una línea guardado como texto JSON; `None` si la columna es NULL, error interno si no se puede leer.
fn detalle_de(texto: Option<&str>) -> Result<Option<Value>, ErrorApi> {
    texto
        .map(|texto| {
            serde_json::from_str(texto)
                .map_err(|error| ErrorApi::Interno(anyhow::anyhow!("detalle de línea inválido: {error}")))
        })
        .transpose()
}

/// Persona resumida (id y nombre) de un recibo.
fn persona_resumida(recibo: &ReciboFila) -> PersonaResumen {
    PersonaResumen { id: recibo.persona_id, nombre_completo: recibo.nombre_completo.clone() }
}

/// Suma de las deducciones de ley de un recibo.
fn deducciones_de(recibo: &ReciboFila) -> Decimal {
    recibo.css + recibo.seguro_educativo + recibo.isr
}

/// Quien no tiene departamento, o lo tiene pero sin horario (con salario y sin jornada: no se pudo calcular).
fn sin_departamento_o_sin_horario(recibo: &ReciboFila) -> bool {
    recibo.departamento.is_none() || (recibo.salario_mensual.is_some() && recibo.tipo_jornada.is_none())
}

/// Todo número sale de la API con exactamente 2 decimales (`11.00`, `3520.00`); las columnas guardan más.
fn con_dos_decimales(monto: Decimal) -> Decimal {
    let mut monto = monto.round_dp_with_strategy(2, rust_decimal::RoundingStrategy::MidpointAwayFromZero);
    monto.rescale(2);
    monto
}

/// Detalle de la planilla: totales, avisos y una fila por persona con el monto de cada concepto.
pub async fn armar_detalle(
    conexion: &mut sqlx::MySqlConnection,
    planilla: &PlanillaFila,
) -> Result<PlanillaDetalle, ErrorApi> {
    let filas = repo::recibos_de_planilla(conexion, planilla.id).await?;
    let ids: Vec<u64> = filas.iter().map(|recibo| recibo.id).collect();
    let mut conceptos: HashMap<u64, BTreeMap<String, Decimal>> = HashMap::new();
    for linea in repo::lineas_de_recibos(conexion, &ids).await? {
        // Los ajustes nunca se compensan: los de ingreso y los de descuento van en dos conceptos, ambos positivos.
        let clase = match (linea.clase.as_str(), linea.tipo.as_str()) {
            ("ajuste", "descuento") => "ajuste_descuento".to_string(),
            ("ajuste", _) => "ajuste_ingreso".to_string(),
            _ => linea.clase,
        };
        *conceptos.entry(linea.recibo_id).or_default().entry(clase).or_default() += linea.monto;
    }
    let totales = TotalesPlanilla {
        ingresos: filas.iter().map(|recibo| recibo.total_ingresos).sum(),
        descuentos: filas.iter().map(|recibo| recibo.total_descuentos).sum(),
        deducciones: filas.iter().map(deducciones_de).sum(),
        neto: filas.iter().map(|recibo| recibo.neto).sum(),
    };
    let quincenas_sin_cerrar = if planilla.tipo == "quincena" {
        repo::quincenas_en_borrador_antes_de(conexion, planilla.inicio).await?.iter().map(|q| q.etiqueta()).collect()
    } else if planilla.estado == "borrador" {
        // XIII mes: las quincenas de la partida que ya son de la app y todavía no se cierran.
        let partida = partida_de(planilla)?;
        repo::quincenas_sin_cerrar_de(conexion, &partida.quincenas()).await?.iter().map(|q| q.etiqueta()).collect()
    } else {
        Vec::new()
    };
    let avisos = AvisosPlanilla {
        sin_salario: filas.iter().filter(|recibo| recibo.salario_mensual.is_none()).map(persona_resumida).collect(),
        sin_departamento: filas
            .iter()
            .filter(|recibo| sin_departamento_o_sin_horario(recibo))
            .map(persona_resumida)
            .collect(),
        neto_negativo: filas.iter().filter(|recibo| recibo.neto < Decimal::ZERO).map(persona_resumida).collect(),
        quincenas_sin_cerrar,
    };
    let recibos = filas
        .into_iter()
        .map(|recibo| {
            Ok(ReciboResumen {
                persona: PersonaDeRecibo {
                    id: recibo.persona_id,
                    nombre_completo: recibo.nombre_completo.clone(),
                    cedula: recibo.cedula.clone(),
                },
                deducciones: deducciones_de(&recibo),
                conceptos: conceptos.remove(&recibo.id).unwrap_or_default(),
                advertencias: advertencias_de(&recibo.advertencias)?,
                departamento: recibo.departamento,
                salario_mensual: recibo.salario_mensual,
                dias_pagables: con_dos_decimales(recibo.dias_pagables),
                total_ingresos: recibo.total_ingresos,
                total_descuentos: recibo.total_descuentos,
                neto: recibo.neto,
            })
        })
        .collect::<Result<Vec<ReciboResumen>, ErrorApi>>()?;
    let resumen = resumen_de(planilla);
    Ok(PlanillaDetalle {
        id: resumen.id,
        tipo: resumen.tipo,
        etiqueta: resumen.etiqueta,
        inicio: resumen.inicio,
        fin: resumen.fin,
        estado: resumen.estado,
        totales,
        avisos,
        recibos,
    })
}

/// Orígenes de una línea tal como se muestran; un tipo de registro desconocido es un error interno.
fn origenes_publicos(filas: Vec<&OrigenFila>) -> Result<OrigenesPublicos, ErrorApi> {
    let registros = filas
        .into_iter()
        .map(|fila| {
            Ok(Origen {
                tipo_registro: TipoRegistro::desde_codigo(&fila.tipo_registro)?,
                registro_id: fila.registro_id,
                fecha: fila.fecha,
                con_efecto: fila.con_efecto,
            })
        })
        .collect::<Result<Vec<Origen>, ErrorApi>>()?;
    Ok(OrigenesPublicos { cantidad_registros: registros.len(), registros })
}

/// Recibo de una persona en la planilla; `NoEncontrado` si la persona no tiene recibo en ella.
pub async fn armar_recibo(
    conexion: &mut sqlx::MySqlConnection,
    planilla: &PlanillaFila,
    persona_id: u64,
) -> Result<Recibo, ErrorApi> {
    let recibo = repo::recibo_de_persona(conexion, planilla.id, persona_id).await?.ok_or(ErrorApi::NoEncontrado)?;
    let lineas: Vec<LineaFila> = repo::lineas_de_recibos(conexion, &[recibo.id]).await?;
    let ids: Vec<u64> = lineas.iter().map(|linea| linea.id).collect();
    let origenes = repo::origenes_de_lineas(conexion, &ids).await?;
    let lineas = lineas
        .into_iter()
        .map(|linea| {
            Ok(LineaPublica {
                origenes: origenes_publicos(origenes.iter().filter(|origen| origen.linea_id == linea.id).collect())?,
                detalle: detalle_de(linea.detalle.as_deref())?,
                clase: linea.clase,
                tipo: linea.tipo,
                concepto: linea.concepto,
                cantidad: linea.cantidad.map(con_dos_decimales),
                monto: linea.monto,
                quincena_origen: linea.quincena_origen,
            })
        })
        .collect::<Result<Vec<LineaPublica>, ErrorApi>>()?;
    let bonos = repo::bonos_de_planilla(conexion, planilla.id)
        .await?
        .into_iter()
        .filter(|bono| bono.persona_id == persona_id)
        .map(|bono| BonoPublico { id: bono.id, concepto: bono.concepto, monto: bono.monto })
        .collect();
    // Una planilla cerrada trae la configuración que se usó; un borrador usa la vigente.
    let configuracion: ConfiguracionPlanilla = match &planilla.configuracion {
        Some(texto) => serde_json::from_str(texto)
            .map_err(|error| ErrorApi::Interno(anyhow::anyhow!("configuración de la planilla inválida: {error}")))?,
        None => repo::leer_configuracion(&mut *conexion).await?,
    };
    Ok(Recibo {
        planilla: resumen_de(planilla),
        empresa: EmpresaRecibo { nombre: configuracion.empresa_nombre, ruc: configuracion.empresa_ruc },
        persona: PersonaCopiada {
            nombre_completo: recibo.nombre_completo,
            cedula: recibo.cedula,
            departamento: recibo.departamento,
            fecha_ingreso: recibo.fecha_ingreso,
        },
        salario_mensual: recibo.salario_mensual,
        tipo_jornada: recibo.tipo_jornada,
        dias_pagables: con_dos_decimales(recibo.dias_pagables),
        lineas,
        bonos,
        total_ingresos: recibo.total_ingresos,
        total_descuentos: recibo.total_descuentos,
        base_gravable: recibo.base_gravable,
        css: recibo.css,
        seguro_educativo: recibo.seguro_educativo,
        isr: recibo.isr,
        neto: recibo.neto,
        saldo_vacaciones: recibo.saldo_vacaciones.map(con_dos_decimales),
        advertencias: advertencias_de(&recibo.advertencias)?,
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn advertencias_ilegibles_son_error_interno() {
        assert_eq!(advertencias_de("[\"Sin salario\"]").unwrap(), vec!["Sin salario".to_string()]);
        assert!(matches!(advertencias_de("no es json"), Err(ErrorApi::Interno(_))));
    }

    #[test]
    fn detalle_null_es_none_e_ilegible_es_error_interno() {
        assert_eq!(detalle_de(None).unwrap(), None);
        assert!(detalle_de(Some("[{\"concepto\":\"A\"}]")).unwrap().is_some());
        assert!(matches!(detalle_de(Some("{roto")), Err(ErrorApi::Interno(_))));
    }
}
