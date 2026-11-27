//! Cálculo puro del recibo quincenal de un empleado: ingresos, descuentos, deducciones de ley y neto.
//! Usa el patrón Estrategia de `deducciones` y redondea a 2 decimales cada línea (mitad lejos de cero).

use chrono::NaiveDate;
use rust_decimal::{Decimal, RoundingStrategy};
use serde::{Deserialize, Serialize};

use super::configuracion::ConfiguracionPlanilla;
use super::deducciones::deducciones_de_ley;
use super::quincena::{dias_de_rango_en_quincena, Quincena};
use crate::error::ErrorApi;

/// Ajuste por un registro tardío de una quincena ya cerrada: monto positivo = ingreso, negativo = descuento.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AjusteQuincenaAnterior {
    pub quincena_original: Quincena,
    pub concepto: String,
    pub monto: Decimal,
}

/// Datos de un empleado para una quincena, ya filtrados a registros aprobados, confirmados o validados.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DatosQuincenaEmpleado {
    pub salario_mensual: Decimal,
    /// Horas de la jornada: 8 diurna, 7.5 mixta, 7 nocturna.
    pub horas_jornada: Decimal,
    /// Rangos de vacaciones aprobadas (extremos incluidos); se cuenta solo la parte dentro de la quincena.
    pub rangos_vacaciones: Vec<(NaiveDate, NaiveDate)>,
    /// Monto de horas extra ya calculado por el módulo de horas extra.
    pub monto_horas_extra: Decimal,
    pub horas_extra: Decimal,
    pub dias_ausencia_injustificada: Decimal,
    pub minutos_tardanza_injustificada: Decimal,
    pub horas_permiso_sin_goce: Decimal,
    pub dias_permiso_sin_goce: Decimal,
    pub ajustes_quincena_anterior: Vec<AjusteQuincenaAnterior>,
}

/// Clase de línea del recibo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TipoLinea {
    Ingreso,
    Descuento,
    Deduccion,
}

/// Una línea del recibo; `monto` siempre es positivo y ya está redondeado a 2 decimales.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LineaRecibo {
    pub concepto: String,
    pub tipo: TipoLinea,
    /// Días, horas o minutos que originan la línea, si aplica.
    pub cantidad: Option<Decimal>,
    pub monto: Decimal,
}

/// Resultado del cálculo de la quincena de un empleado.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReciboCalculado {
    pub quincena: Quincena,
    pub lineas: Vec<LineaRecibo>,
    pub total_ingresos: Decimal,
    pub total_descuentos: Decimal,
    pub base_gravable: Decimal,
    pub css: Decimal,
    pub seguro_educativo: Decimal,
    pub isr: Decimal,
    pub neto: Decimal,
    /// Valor del día sin redondear (informativo).
    pub valor_dia: Decimal,
    /// Valor de la hora sin redondear (informativo).
    pub valor_hora: Decimal,
}

/// Redondea un monto a 2 decimales con la regla "mitad lejos de cero" (63.375 → 63.38).
pub fn redondear_monto(monto: Decimal) -> Decimal {
    monto.round_dp_with_strategy(2, RoundingStrategy::MidpointAwayFromZero)
}

/// Valor del día = salario_mensual / dias_por_mes, sin redondear.
pub fn valor_dia(salario_mensual: Decimal, cfg: &ConfiguracionPlanilla) -> Decimal {
    salario_mensual / cfg.dias_por_mes
}

/// Valor de la hora = salario_mensual / dias_por_mes / horas_jornada, sin redondear.
pub fn valor_hora(salario_mensual: Decimal, horas_jornada: Decimal, cfg: &ConfiguracionPlanilla) -> Decimal {
    salario_mensual / cfg.dias_por_mes / horas_jornada
}

/// Monto de `dias` días: salario × días / dias_por_mes (multiplica antes de dividir para no perder precisión).
fn monto_por_dias(dias: Decimal, salario_mensual: Decimal, cfg: &ConfiguracionPlanilla) -> Decimal {
    salario_mensual * dias / cfg.dias_por_mes
}

/// Monto de `horas` horas: salario × horas / (dias_por_mes × horas_jornada).
fn monto_por_horas(horas: Decimal, datos: &DatosQuincenaEmpleado, cfg: &ConfiguracionPlanilla) -> Decimal {
    datos.salario_mensual * horas / (cfg.dias_por_mes * datos.horas_jornada)
}

/// Rechaza datos que harían un cálculo sin sentido (salario negativo, jornada no positiva, cantidades negativas).
fn validar_datos(datos: &DatosQuincenaEmpleado) -> Result<(), ErrorApi> {
    if datos.salario_mensual < Decimal::ZERO {
        return Err(ErrorApi::Validacion {
            codigo: "salario_invalido",
            mensaje: "El salario mensual no puede ser negativo.".into(),
        });
    }
    if datos.horas_jornada <= Decimal::ZERO {
        return Err(ErrorApi::Validacion {
            codigo: "jornada_invalida",
            mensaje: "Las horas de la jornada deben ser mayores que cero.".into(),
        });
    }
    let cantidades = [
        datos.monto_horas_extra,
        datos.horas_extra,
        datos.dias_ausencia_injustificada,
        datos.minutos_tardanza_injustificada,
        datos.horas_permiso_sin_goce,
        datos.dias_permiso_sin_goce,
    ];
    if cantidades.iter().any(|cantidad| *cantidad < Decimal::ZERO) {
        return Err(ErrorApi::Validacion {
            codigo: "cantidad_invalida",
            mensaje: "Las horas, días, minutos y montos de la quincena no pueden ser negativos.".into(),
        });
    }
    Ok(())
}

/// Agrega la línea solo si su monto no es cero.
fn agregar_si_no_es_cero(lineas: &mut Vec<LineaRecibo>, concepto: &str, tipo: TipoLinea, cantidad: Option<Decimal>, monto: Decimal) {
    if !monto.is_zero() {
        lineas.push(LineaRecibo { concepto: concepto.to_string(), tipo, cantidad, monto });
    }
}

/// Suma los montos de las líneas de un tipo.
fn sumar_lineas(lineas: &[LineaRecibo], tipo: TipoLinea) -> Decimal {
    lineas.iter().filter(|linea| linea.tipo == tipo).map(|linea| linea.monto).sum()
}

/// Calcula el recibo de la quincena `q` para un empleado según las reglas de §6.6 del diseño.
pub fn calcular_recibo(
    q: Quincena,
    datos: &DatosQuincenaEmpleado,
    cfg: &ConfiguracionPlanilla,
) -> Result<ReciboCalculado, ErrorApi> {
    validar_datos(datos)?;
    let salario = datos.salario_mensual;
    let mut lineas = Vec::new();

    // Ingresos. La quincena siempre vale `dias_por_quincena` días: el salario de la quincena se redondea una vez
    // y las vacaciones se restan de él, así ordinario + vacaciones suma exactamente el salario de la quincena.
    let dias_en_rangos: u32 =
        datos.rangos_vacaciones.iter().map(|(desde, hasta)| dias_de_rango_en_quincena(*desde, *hasta, q)).sum();
    let dias_vacaciones = Decimal::from(dias_en_rangos).min(cfg.dias_por_quincena);
    let salario_quincena = redondear_monto(monto_por_dias(cfg.dias_por_quincena, salario, cfg));
    let vacaciones_pagadas = redondear_monto(monto_por_dias(dias_vacaciones, salario, cfg));
    lineas.push(LineaRecibo {
        concepto: "Salario ordinario".into(),
        tipo: TipoLinea::Ingreso,
        cantidad: Some(cfg.dias_por_quincena - dias_vacaciones),
        monto: salario_quincena - vacaciones_pagadas,
    });
    agregar_si_no_es_cero(&mut lineas, "Vacaciones pagadas", TipoLinea::Ingreso, Some(dias_vacaciones), vacaciones_pagadas);
    agregar_si_no_es_cero(
        &mut lineas,
        "Horas extra",
        TipoLinea::Ingreso,
        Some(datos.horas_extra),
        redondear_monto(datos.monto_horas_extra),
    );

    // Descuentos.
    agregar_si_no_es_cero(
        &mut lineas,
        "Ausencia injustificada",
        TipoLinea::Descuento,
        Some(datos.dias_ausencia_injustificada),
        redondear_monto(monto_por_dias(datos.dias_ausencia_injustificada, salario, cfg)),
    );
    agregar_si_no_es_cero(
        &mut lineas,
        "Tardanza injustificada",
        TipoLinea::Descuento,
        Some(datos.minutos_tardanza_injustificada),
        redondear_monto(monto_por_horas(datos.minutos_tardanza_injustificada / Decimal::from(60), datos, cfg)),
    );
    agregar_si_no_es_cero(
        &mut lineas,
        "Permiso sin goce (horas)",
        TipoLinea::Descuento,
        Some(datos.horas_permiso_sin_goce),
        redondear_monto(monto_por_horas(datos.horas_permiso_sin_goce, datos, cfg)),
    );
    agregar_si_no_es_cero(
        &mut lineas,
        "Permiso sin goce (días)",
        TipoLinea::Descuento,
        Some(datos.dias_permiso_sin_goce),
        redondear_monto(monto_por_dias(datos.dias_permiso_sin_goce, salario, cfg)),
    );

    // Ajustes por registros tardíos de quincenas ya cerradas.
    for ajuste in &datos.ajustes_quincena_anterior {
        let monto = redondear_monto(ajuste.monto);
        let tipo = if monto > Decimal::ZERO { TipoLinea::Ingreso } else { TipoLinea::Descuento };
        let concepto =
            format!("Ajuste de quincena anterior ({}): {}", ajuste.quincena_original.etiqueta(), ajuste.concepto);
        agregar_si_no_es_cero(&mut lineas, &concepto, tipo, None, monto.abs());
    }

    let total_ingresos = sumar_lineas(&lineas, TipoLinea::Ingreso);
    let total_descuentos = sumar_lineas(&lineas, TipoLinea::Descuento);
    let base_gravable = total_ingresos - total_descuentos;

    // Deducciones de ley (Estrategia): cada una se redondea por separado.
    let mut montos_deducciones = Vec::new();
    for deduccion in deducciones_de_ley() {
        let monto = redondear_monto(deduccion.calcular(base_gravable, salario, cfg));
        agregar_si_no_es_cero(&mut lineas, deduccion.nombre(), TipoLinea::Deduccion, None, monto);
        montos_deducciones.push(monto);
    }
    let (css, seguro_educativo, isr) = (montos_deducciones[0], montos_deducciones[1], montos_deducciones[2]);

    Ok(ReciboCalculado {
        quincena: q,
        lineas,
        total_ingresos,
        total_descuentos,
        base_gravable,
        css,
        seguro_educativo,
        isr,
        neto: base_gravable - css - seguro_educativo - isr,
        valor_dia: valor_dia(salario, cfg),
        valor_hora: valor_hora(salario, datos.horas_jornada, cfg),
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::planilla::quincena::MitadMes;
    use std::str::FromStr;

    fn d(texto: &str) -> Decimal {
        Decimal::from_str(texto).unwrap()
    }

    fn fecha(anio: i32, mes: u32, dia: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(anio, mes, dia).unwrap()
    }

    fn quincena(anio: i32, mes: u32, mitad: MitadMes) -> Quincena {
        Quincena::nueva(anio, mes, mitad).unwrap()
    }

    /// Empleado con salario 1300, jornada diurna de 8 h y sin novedades.
    fn datos_base() -> DatosQuincenaEmpleado {
        DatosQuincenaEmpleado {
            salario_mensual: d("1300"),
            horas_jornada: d("8"),
            rangos_vacaciones: vec![],
            monto_horas_extra: Decimal::ZERO,
            horas_extra: Decimal::ZERO,
            dias_ausencia_injustificada: Decimal::ZERO,
            minutos_tardanza_injustificada: Decimal::ZERO,
            horas_permiso_sin_goce: Decimal::ZERO,
            dias_permiso_sin_goce: Decimal::ZERO,
            ajustes_quincena_anterior: vec![],
        }
    }

    fn linea<'a>(recibo: &'a ReciboCalculado, concepto: &str) -> &'a LineaRecibo {
        recibo.lineas.iter().find(|l| l.concepto == concepto).unwrap_or_else(|| panic!("falta la línea {concepto}"))
    }

    fn calcular(q: Quincena, datos: &DatosQuincenaEmpleado) -> ReciboCalculado {
        calcular_recibo(q, datos, &ConfiguracionPlanilla::default()).unwrap()
    }

    #[test]
    fn redondeo_mitad_lejos_de_cero() {
        assert_eq!(redondear_monto(d("63.375")), d("63.38"));
        assert_eq!(redondear_monto(d("8.125")), d("8.13"));
        assert_eq!(redondear_monto(d("-8.125")), d("-8.13"));
        assert_eq!(redondear_monto(d("2.7083")), d("2.71"));
    }

    #[test]
    fn valor_dia_y_valor_hora_sin_redondear() {
        let cfg = ConfiguracionPlanilla::default();
        let dia = valor_dia(d("1300"), &cfg);
        assert!(dia > d("43.3333333") && dia < d("43.3333334"));
        let hora = valor_hora(d("1300"), d("8"), &cfg);
        assert!(hora > d("5.4166666") && hora < d("5.4166667"));
        // Jornada mixta (7.5 h) y nocturna (7 h): la hora vale más.
        assert_eq!(redondear_monto(valor_hora(d("1300"), d("7.5"), &cfg)), d("5.78"));
        assert_eq!(redondear_monto(valor_hora(d("1300"), d("7"), &cfg)), d("6.19"));
    }

    #[test]
    fn caso_ancla_salario_1300_sin_novedades() {
        // 650 de salario; CSS 63.375 → 63.38; SE 8.125 → 8.13; ISR 885/26 = 34.038… → 34.04.
        // Neto = 650 − 63.38 − 8.13 − 34.04 = 544.45.
        let recibo = calcular(quincena(2026, 11, MitadMes::Primera), &datos_base());
        assert_eq!(linea(&recibo, "Salario ordinario").monto, d("650.00"));
        assert_eq!(linea(&recibo, "Salario ordinario").cantidad, Some(d("15")));
        assert_eq!(recibo.total_ingresos, d("650.00"));
        assert_eq!(recibo.total_descuentos, d("0"));
        assert_eq!(recibo.base_gravable, d("650.00"));
        assert_eq!(recibo.css, d("63.38"));
        assert_eq!(recibo.seguro_educativo, d("8.13"));
        assert_eq!(recibo.isr, d("34.04"));
        assert_eq!(recibo.neto, d("544.45"));
        assert_eq!(redondear_monto(recibo.valor_dia), d("43.33"));
        // Solo salario ordinario y las tres deducciones: las líneas en cero se omiten.
        let conceptos: Vec<_> = recibo.lineas.iter().map(|l| l.concepto.as_str()).collect();
        assert_eq!(conceptos, ["Salario ordinario", "CSS", "Seguro Educativo", "ISR"]);
    }

    #[test]
    fn cinco_dias_de_vacaciones_parten_el_salario_de_la_quincena() {
        // 5 × 43.333… = 216.666… → 216.67; ordinario = 650.00 − 216.67 = 433.33.
        let mut datos = datos_base();
        datos.rangos_vacaciones = vec![(fecha(2026, 11, 3), fecha(2026, 11, 7))];
        let recibo = calcular(quincena(2026, 11, MitadMes::Primera), &datos);
        let vacaciones = linea(&recibo, "Vacaciones pagadas");
        let ordinario = linea(&recibo, "Salario ordinario");
        assert_eq!(vacaciones.monto, d("216.67"));
        assert_eq!(vacaciones.cantidad, Some(d("5")));
        assert_eq!(ordinario.monto, d("433.33"));
        assert_eq!(ordinario.cantidad, Some(d("10")));
        assert_eq!(recibo.total_ingresos, d("650.00"));
        assert_eq!(recibo.neto, d("544.45"));
    }

    #[test]
    fn vacaciones_que_cruzan_quincenas_solo_cuentan_su_parte() {
        // 10–20 nov: 6 días en la primera quincena (10–15) y 5 en la segunda (16–20).
        let mut datos = datos_base();
        datos.rangos_vacaciones = vec![(fecha(2026, 11, 10), fecha(2026, 11, 20))];
        let primera = calcular(quincena(2026, 11, MitadMes::Primera), &datos);
        let segunda = calcular(quincena(2026, 11, MitadMes::Segunda), &datos);
        // 6 × 43.333… = 260.00; 5 × 43.333… = 216.67.
        assert_eq!(linea(&primera, "Vacaciones pagadas").monto, d("260.00"));
        assert_eq!(linea(&primera, "Salario ordinario").monto, d("390.00"));
        assert_eq!(linea(&segunda, "Vacaciones pagadas").monto, d("216.67"));
        assert_eq!(linea(&segunda, "Salario ordinario").monto, d("433.33"));
    }

    #[test]
    fn vacaciones_de_16_dias_en_quincena_de_16_dias_topan_en_15() {
        // 16 dic 2026 – 4 ene 2027 (20 días); en la quincena 16–31 dic caen 16, tope 15.
        let mut datos = datos_base();
        datos.rangos_vacaciones = vec![(fecha(2026, 12, 16), fecha(2027, 1, 4))];
        let recibo = calcular(quincena(2026, 12, MitadMes::Segunda), &datos);
        assert_eq!(linea(&recibo, "Vacaciones pagadas").monto, d("650.00"));
        assert_eq!(linea(&recibo, "Vacaciones pagadas").cantidad, Some(d("15")));
        assert_eq!(linea(&recibo, "Salario ordinario").monto, d("0.00"));
        assert_eq!(linea(&recibo, "Salario ordinario").cantidad, Some(d("0")));
        assert_eq!(recibo.total_ingresos, d("650.00"));
        // En enero caen 4 días: 4 × 43.333… = 173.33.
        let enero = calcular(quincena(2027, 1, MitadMes::Primera), &datos);
        assert_eq!(linea(&enero, "Vacaciones pagadas").monto, d("173.33"));
        assert_eq!(linea(&enero, "Salario ordinario").monto, d("476.67"));
    }

    #[test]
    fn varios_rangos_suman_y_respetan_el_tope() {
        let mut datos = datos_base();
        datos.rangos_vacaciones = vec![(fecha(2026, 11, 1), fecha(2026, 11, 10)), (fecha(2026, 11, 9), fecha(2026, 11, 15))];
        // 10 + 7 = 17 días → tope 15.
        let recibo = calcular(quincena(2026, 11, MitadMes::Primera), &datos);
        assert_eq!(linea(&recibo, "Vacaciones pagadas").cantidad, Some(d("15")));
        assert_eq!(linea(&recibo, "Salario ordinario").monto, d("0.00"));
    }

    #[test]
    fn descuentos_de_ausencia_tardanza_y_permiso_por_horas() {
        // valor_hora = 5.41666…; 1 día = 43.33; 30 min = 2.708… → 2.71; 2 h = 10.833… → 10.83.
        // Descuentos = 56.87; base = 593.13; CSS 57.830175 → 57.83; SE 7.414125 → 7.41; ISR 34.04.
        // Neto = 593.13 − 57.83 − 7.41 − 34.04 = 493.85.
        let mut datos = datos_base();
        datos.dias_ausencia_injustificada = d("1");
        datos.minutos_tardanza_injustificada = d("30");
        datos.horas_permiso_sin_goce = d("2");
        let recibo = calcular(quincena(2026, 11, MitadMes::Primera), &datos);
        assert_eq!(linea(&recibo, "Ausencia injustificada").monto, d("43.33"));
        assert_eq!(linea(&recibo, "Tardanza injustificada").monto, d("2.71"));
        assert_eq!(linea(&recibo, "Tardanza injustificada").cantidad, Some(d("30")));
        assert_eq!(linea(&recibo, "Permiso sin goce (horas)").monto, d("10.83"));
        assert!(recibo.lineas.iter().all(|l| l.concepto != "Permiso sin goce (días)"));
        assert_eq!(recibo.total_descuentos, d("56.87"));
        assert_eq!(recibo.base_gravable, d("593.13"));
        assert_eq!(recibo.css, d("57.83"));
        assert_eq!(recibo.seguro_educativo, d("7.41"));
        assert_eq!(recibo.isr, d("34.04"));
        assert_eq!(recibo.neto, d("493.85"));
    }

    #[test]
    fn permiso_sin_goce_por_horas_y_por_dias_van_en_lineas_separadas() {
        // 2 h = 10.83; 2 días = 86.666… → 86.67.
        let mut datos = datos_base();
        datos.horas_permiso_sin_goce = d("2");
        datos.dias_permiso_sin_goce = d("2");
        let recibo = calcular(quincena(2026, 11, MitadMes::Primera), &datos);
        assert_eq!(linea(&recibo, "Permiso sin goce (horas)").monto, d("10.83"));
        assert_eq!(linea(&recibo, "Permiso sin goce (días)").monto, d("86.67"));
        assert_eq!(recibo.total_descuentos, d("97.50"));
    }

    #[test]
    fn horas_extra_suman_a_ingresos_y_a_la_base() {
        // Base = 692.50; CSS 67.51875 → 67.52; SE 8.65625 → 8.66; ISR 34.04 (se proyecta solo con el salario).
        // Neto = 692.50 − 67.52 − 8.66 − 34.04 = 582.28.
        let mut datos = datos_base();
        datos.monto_horas_extra = d("42.50");
        datos.horas_extra = d("6");
        let recibo = calcular(quincena(2026, 11, MitadMes::Primera), &datos);
        let extra = linea(&recibo, "Horas extra");
        assert_eq!(extra.monto, d("42.50"));
        assert_eq!(extra.tipo, TipoLinea::Ingreso);
        assert_eq!(extra.cantidad, Some(d("6")));
        assert_eq!(recibo.total_ingresos, d("692.50"));
        assert_eq!(recibo.base_gravable, d("692.50"));
        assert_eq!(recibo.css, d("67.52"));
        assert_eq!(recibo.seguro_educativo, d("8.66"));
        assert_eq!(recibo.isr, d("34.04"));
        assert_eq!(recibo.neto, d("582.28"));
    }

    #[test]
    fn ajuste_negativo_de_quincena_anterior_es_descuento() {
        // Base = 650 − 43.33 = 606.67; CSS 59.150325 → 59.15; SE 7.583375 → 7.58; ISR 34.04.
        // Neto = 606.67 − 59.15 − 7.58 − 34.04 = 505.90.
        let mut datos = datos_base();
        datos.ajustes_quincena_anterior = vec![AjusteQuincenaAnterior {
            quincena_original: quincena(2026, 11, MitadMes::Primera),
            concepto: "Ausencia injustificada".into(),
            monto: d("-43.33"),
        }];
        let recibo = calcular(quincena(2026, 11, MitadMes::Segunda), &datos);
        let ajuste = linea(&recibo, "Ajuste de quincena anterior (1–15 nov 2026): Ausencia injustificada");
        assert_eq!(ajuste.tipo, TipoLinea::Descuento);
        assert_eq!(ajuste.monto, d("43.33"));
        assert_eq!(ajuste.cantidad, None);
        assert_eq!(recibo.total_descuentos, d("43.33"));
        assert_eq!(recibo.base_gravable, d("606.67"));
        assert_eq!(recibo.css, d("59.15"));
        assert_eq!(recibo.seguro_educativo, d("7.58"));
        assert_eq!(recibo.neto, d("505.90"));
    }

    #[test]
    fn ajuste_positivo_es_ingreso_y_ajuste_cero_se_omite() {
        let mut datos = datos_base();
        datos.ajustes_quincena_anterior = vec![
            AjusteQuincenaAnterior {
                quincena_original: quincena(2026, 10, MitadMes::Segunda),
                concepto: "Horas extra".into(),
                monto: d("20"),
            },
            AjusteQuincenaAnterior {
                quincena_original: quincena(2026, 10, MitadMes::Segunda),
                concepto: "Nada".into(),
                monto: Decimal::ZERO,
            },
        ];
        let recibo = calcular(quincena(2026, 11, MitadMes::Primera), &datos);
        let ajuste = linea(&recibo, "Ajuste de quincena anterior (16–31 oct 2026): Horas extra");
        assert_eq!(ajuste.tipo, TipoLinea::Ingreso);
        assert_eq!(ajuste.monto, d("20.00"));
        assert_eq!(recibo.total_ingresos, d("670.00"));
        assert!(recibo.lineas.iter().all(|l| !l.concepto.ends_with("Nada")));
    }

    #[test]
    fn otra_configuracion_cambia_el_resultado() {
        // CSS 10 % sobre 650 = 65.00; neto = 650 − 65 − 8.13 − 34.04 = 542.83.
        let cfg = ConfiguracionPlanilla { porcentaje_css: d("0.10"), ..ConfiguracionPlanilla::default() };
        let recibo = calcular_recibo(quincena(2026, 11, MitadMes::Primera), &datos_base(), &cfg).unwrap();
        assert_eq!(recibo.css, d("65.00"));
        assert_eq!(recibo.neto, d("542.83"));
    }

    #[test]
    fn salario_bajo_no_tiene_linea_de_isr() {
        // 800/2 = 400; CSS 39.00; SE 5.00; ISR 0 (10 400 anual) → neto 356.00.
        let mut datos = datos_base();
        datos.salario_mensual = d("800");
        let recibo = calcular(quincena(2026, 11, MitadMes::Primera), &datos);
        assert_eq!(recibo.isr, d("0"));
        assert!(recibo.lineas.iter().all(|l| l.concepto != "ISR"));
        assert_eq!(recibo.neto, d("356.00"));
    }

    #[test]
    fn salario_negativo_es_invalido() {
        let mut datos = datos_base();
        datos.salario_mensual = d("-1");
        match calcular_recibo(quincena(2026, 11, MitadMes::Primera), &datos, &ConfiguracionPlanilla::default()) {
            Err(ErrorApi::Validacion { codigo, .. }) => assert_eq!(codigo, "salario_invalido"),
            otro => panic!("se esperaba salario_invalido, llegó {otro:?}"),
        }
    }

    #[test]
    fn jornada_cero_es_invalida() {
        let mut datos = datos_base();
        datos.horas_jornada = Decimal::ZERO;
        match calcular_recibo(quincena(2026, 11, MitadMes::Primera), &datos, &ConfiguracionPlanilla::default()) {
            Err(ErrorApi::Validacion { codigo, .. }) => assert_eq!(codigo, "jornada_invalida"),
            otro => panic!("se esperaba jornada_invalida, llegó {otro:?}"),
        }
    }

    #[test]
    fn cantidad_negativa_es_invalida() {
        let mut datos = datos_base();
        datos.minutos_tardanza_injustificada = d("-5");
        match calcular_recibo(quincena(2026, 11, MitadMes::Primera), &datos, &ConfiguracionPlanilla::default()) {
            Err(ErrorApi::Validacion { codigo, .. }) => assert_eq!(codigo, "cantidad_invalida"),
            otro => panic!("se esperaba cantidad_invalida, llegó {otro:?}"),
        }
    }

    #[test]
    fn recibo_se_serializa_con_tipos_en_snake_case() {
        let recibo = calcular(quincena(2026, 11, MitadMes::Primera), &datos_base());
        let json = serde_json::to_value(&recibo).unwrap();
        assert_eq!(json["quincena"]["mitad"], "primera");
        assert_eq!(json["lineas"][0]["tipo"], "ingreso");
        assert_eq!(json["lineas"][1]["tipo"], "deduccion");
    }
}
