//! Cálculo puro del recibo quincenal de un empleado: ingresos, descuentos, deducciones de ley y neto.
//! Usa el patrón Estrategia de `deducciones` y redondea a 2 decimales cada línea (mitad lejos de cero).

use rust_decimal::{Decimal, RoundingStrategy};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use super::configuracion::ConfiguracionPlanilla;
use super::deducciones::deducciones_de_ley;
use super::quincena::Quincena;
use crate::error::ErrorApi;

/// Ajuste por un registro tardío de una quincena ya cerrada: monto positivo = ingreso, negativo = descuento.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AjusteQuincenaAnterior {
    pub quincena_original: Quincena,
    pub concepto: String,
    pub monto: Decimal,
}

/// Concepto con que el recibo muestra un ajuste: "Ajuste de quincena anterior (1–15 oct 2026): Ausencia injustificada".
pub fn concepto_de_ajuste(ajuste: &AjusteQuincenaAnterior) -> String {
    format!("Ajuste de quincena anterior ({}): {}", ajuste.quincena_original.etiqueta(), ajuste.concepto)
}

/// Datos de un empleado para una quincena, ya filtrados a registros aprobados, confirmados o validados.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DatosQuincenaEmpleado {
    pub salario_mensual: Decimal,
    /// Horas de la jornada: 8 diurna, 7.5 mixta, 7 nocturna.
    pub horas_jornada: Decimal,
    /// Días de la quincena que se pagan (menos que `dias_por_quincena` si ingresó a mitad de la quincena).
    pub dias_pagables: Decimal,
    /// Días laborables de vacaciones dentro de la quincena, ya contados con el horario vigente.
    pub dias_vacaciones: Decimal,
    /// Monto de horas extra ya calculado por el módulo de horas extra.
    pub monto_horas_extra: Decimal,
    pub horas_extra: Decimal,
    pub dias_ausencia_injustificada: Decimal,
    pub minutos_tardanza_injustificada: Decimal,
    pub horas_permiso_sin_goce: Decimal,
    pub dias_permiso_sin_goce: Decimal,
    pub ajustes_quincena_anterior: Vec<AjusteQuincenaAnterior>,
    pub bonos: Vec<BonoCalculo>,
}

/// Un bono de la quincena: concepto y monto (gravable para CSS y Seguro Educativo).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BonoCalculo {
    pub concepto: String,
    pub monto: Decimal,
}

/// Clase de línea del recibo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TipoLinea {
    Ingreso,
    Descuento,
    Deduccion,
}

/// Rubro de una línea, estable para agrupar y mostrar sin depender del texto del concepto.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClaseLinea {
    SalarioOrdinario,
    Vacaciones,
    HorasExtra,
    Bonos,
    Ajuste,
    Ausencia,
    Tardanza,
    PermisoHoras,
    PermisoDia,
    Css,
    SeguroEducativo,
    Isr,
    Decimo,
}

/// Una línea del recibo; `monto` siempre es positivo y ya está redondeado a 2 decimales.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LineaRecibo {
    pub concepto: String,
    pub tipo: TipoLinea,
    pub clase: ClaseLinea,
    /// Días, horas o minutos que originan la línea, si aplica.
    pub cantidad: Option<Decimal>,
    pub monto: Decimal,
    /// Desglose opcional (bonos, quincenas del XIII mes).
    pub detalle: Option<Value>,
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
fn validar_datos(datos: &DatosQuincenaEmpleado, cfg: &ConfiguracionPlanilla) -> Result<(), ErrorApi> {
    if datos.dias_pagables > cfg.dias_por_quincena {
        return Err(ErrorApi::Validacion {
            codigo: "cantidad_invalida",
            mensaje: "Los días pagables no pueden pasar de los días de la quincena.".into(),
        });
    }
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
        datos.dias_pagables,
        datos.dias_vacaciones,
        datos.monto_horas_extra,
        datos.horas_extra,
        datos.dias_ausencia_injustificada,
        datos.minutos_tardanza_injustificada,
        datos.horas_permiso_sin_goce,
        datos.dias_permiso_sin_goce,
    ];
    if cantidades.iter().any(|cantidad| *cantidad < Decimal::ZERO) || datos.bonos.iter().any(|bono| bono.monto < Decimal::ZERO) {
        return Err(ErrorApi::Validacion {
            codigo: "cantidad_invalida",
            mensaje: "Las horas, días, minutos y montos de la quincena no pueden ser negativos.".into(),
        });
    }
    Ok(())
}

/// Agrega la línea solo si su monto no es cero.
fn agregar_si_no_es_cero(
    lineas: &mut Vec<LineaRecibo>,
    concepto: &str,
    tipo: TipoLinea,
    clase: ClaseLinea,
    cantidad: Option<Decimal>,
    monto: Decimal,
) {
    if !monto.is_zero() {
        lineas.push(LineaRecibo { concepto: concepto.to_string(), tipo, clase, cantidad, monto, detalle: None });
    }
}

/// Suma los montos de las líneas de un tipo.
fn sumar_lineas(lineas: &[LineaRecibo], tipo: TipoLinea) -> Decimal {
    lineas.iter().filter(|linea| linea.tipo == tipo).map(|linea| linea.monto).sum()
}

/// Calcula el recibo de la quincena `q` para un empleado según el diseño de la planilla (§4).
pub fn calcular_recibo(
    q: Quincena,
    datos: &DatosQuincenaEmpleado,
    cfg: &ConfiguracionPlanilla,
) -> Result<ReciboCalculado, ErrorApi> {
    use ClaseLinea as C;
    use TipoLinea::{Descuento, Deduccion, Ingreso};
    validar_datos(datos, cfg)?;
    let salario = datos.salario_mensual;
    let mut lineas = Vec::new();

    // Ingresos. El salario de los días pagables se redondea una vez y las vacaciones se restan de él, así
    // ordinario + vacaciones suma exactamente ese salario (y con la quincena completa, salario / 2).
    let dias_vacaciones = datos.dias_vacaciones.min(datos.dias_pagables);
    let salario_pagable = redondear_monto(monto_por_dias(datos.dias_pagables, salario, cfg));
    let vacaciones_pagadas = redondear_monto(monto_por_dias(dias_vacaciones, salario, cfg));
    lineas.push(LineaRecibo {
        concepto: "Salario ordinario".into(),
        tipo: Ingreso,
        clase: C::SalarioOrdinario,
        cantidad: Some(datos.dias_pagables - dias_vacaciones),
        monto: salario_pagable - vacaciones_pagadas,
        detalle: None,
    });
    agregar_si_no_es_cero(&mut lineas, "Vacaciones pagadas", Ingreso, C::Vacaciones, Some(dias_vacaciones), vacaciones_pagadas);
    agregar_si_no_es_cero(
        &mut lineas,
        "Horas extra",
        Ingreso,
        C::HorasExtra,
        Some(datos.horas_extra),
        redondear_monto(datos.monto_horas_extra),
    );
    let total_bonos: Decimal = datos.bonos.iter().map(|bono| redondear_monto(bono.monto)).sum();
    if !total_bonos.is_zero() {
        let detalle: Vec<Value> = datos
            .bonos
            .iter()
            .map(|bono| json!({ "concepto": bono.concepto, "monto": redondear_monto(bono.monto) }))
            .collect();
        lineas.push(LineaRecibo {
            concepto: "Bonos".into(),
            tipo: Ingreso,
            clase: C::Bonos,
            cantidad: None,
            monto: total_bonos,
            detalle: Some(Value::Array(detalle)),
        });
    }

    // Descuentos.
    agregar_si_no_es_cero(
        &mut lineas,
        "Ausencia injustificada",
        Descuento,
        C::Ausencia,
        Some(datos.dias_ausencia_injustificada),
        redondear_monto(monto_por_dias(datos.dias_ausencia_injustificada, salario, cfg)),
    );
    agregar_si_no_es_cero(
        &mut lineas,
        "Tardanza injustificada",
        Descuento,
        C::Tardanza,
        Some(datos.minutos_tardanza_injustificada),
        redondear_monto(monto_por_horas(datos.minutos_tardanza_injustificada / Decimal::from(60), datos, cfg)),
    );
    agregar_si_no_es_cero(
        &mut lineas,
        "Permiso sin goce (horas)",
        Descuento,
        C::PermisoHoras,
        Some(datos.horas_permiso_sin_goce),
        redondear_monto(monto_por_horas(datos.horas_permiso_sin_goce, datos, cfg)),
    );
    agregar_si_no_es_cero(
        &mut lineas,
        "Permiso sin goce (días)",
        Descuento,
        C::PermisoDia,
        Some(datos.dias_permiso_sin_goce),
        redondear_monto(monto_por_dias(datos.dias_permiso_sin_goce, salario, cfg)),
    );

    // Ajustes por registros tardíos de quincenas ya cerradas.
    for ajuste in &datos.ajustes_quincena_anterior {
        let monto = redondear_monto(ajuste.monto);
        let tipo = if monto > Decimal::ZERO { Ingreso } else { Descuento };
        let concepto = concepto_de_ajuste(ajuste);
        agregar_si_no_es_cero(&mut lineas, &concepto, tipo, C::Ajuste, None, monto.abs());
    }

    let total_ingresos = sumar_lineas(&lineas, Ingreso);
    let total_descuentos = sumar_lineas(&lineas, Descuento);
    let base_gravable = total_ingresos - total_descuentos;

    // Deducciones de ley (Estrategia): cada una se redondea por separado; el ISR se prorratea por los días pagables.
    let mut montos_deducciones = Vec::new();
    for deduccion in deducciones_de_ley() {
        let mut monto = deduccion.calcular(base_gravable, salario, cfg);
        if deduccion.se_prorratea() {
            monto = monto * datos.dias_pagables / cfg.dias_por_quincena;
        }
        let monto = redondear_monto(monto);
        agregar_si_no_es_cero(&mut lineas, deduccion.nombre(), Deduccion, deduccion.clase(), None, monto);
        montos_deducciones.push((deduccion.clase(), monto));
    }
    let monto_de = |clase: C| montos_deducciones.iter().find(|(c, _)| *c == clase).map_or(Decimal::ZERO, |(_, monto)| *monto);
    let (css, seguro_educativo, isr) = (monto_de(C::Css), monto_de(C::SeguroEducativo), monto_de(C::Isr));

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

    fn marzo() -> Quincena {
        Quincena::nueva(2027, 3, MitadMes::Primera).unwrap()
    }

    /// Configuración de lunes a viernes: 22 días al mes, 11 por quincena.
    fn cfg_cinco_dias() -> ConfiguracionPlanilla {
        ConfiguracionPlanilla::default().con_dias_laborables(5)
    }

    /// Empleado con salario 880, jornada diurna de 8 h, quincena completa (11 días) y sin novedades.
    fn datos_base() -> DatosQuincenaEmpleado {
        DatosQuincenaEmpleado {
            salario_mensual: d("880"),
            horas_jornada: d("8"),
            dias_pagables: d("11"),
            dias_vacaciones: Decimal::ZERO,
            monto_horas_extra: Decimal::ZERO,
            horas_extra: Decimal::ZERO,
            dias_ausencia_injustificada: Decimal::ZERO,
            minutos_tardanza_injustificada: Decimal::ZERO,
            horas_permiso_sin_goce: Decimal::ZERO,
            dias_permiso_sin_goce: Decimal::ZERO,
            ajustes_quincena_anterior: vec![],
            bonos: vec![],
        }
    }

    fn linea<'a>(recibo: &'a ReciboCalculado, concepto: &str) -> &'a LineaRecibo {
        recibo.lineas.iter().find(|l| l.concepto == concepto).unwrap_or_else(|| panic!("falta la línea {concepto}"))
    }

    fn calcular(datos: &DatosQuincenaEmpleado) -> ReciboCalculado {
        calcular_recibo(marzo(), datos, &cfg_cinco_dias()).unwrap()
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
        assert_eq!(redondear_monto(valor_hora(d("1300"), d("7.5"), &cfg)), d("5.78"));
        assert_eq!(redondear_monto(valor_hora(d("1300"), d("7"), &cfg)), d("6.19"));
    }

    #[test]
    fn quincena_completa_suma_medio_salario() {
        let recibo = calcular(&datos_base());
        let ordinario = linea(&recibo, "Salario ordinario");
        assert_eq!(ordinario.monto, d("440.00"));
        assert_eq!(ordinario.cantidad, Some(d("11")));
        assert_eq!(ordinario.clase, ClaseLinea::SalarioOrdinario);
        assert!(recibo.lineas.iter().all(|l| l.clase != ClaseLinea::Vacaciones));
        assert_eq!(recibo.total_ingresos, d("440.00"));
    }

    #[test]
    fn vacaciones_en_dias_laborables() {
        let mut datos = datos_base();
        datos.dias_vacaciones = d("3");
        let recibo = calcular(&datos);
        let vacaciones = linea(&recibo, "Vacaciones pagadas");
        assert_eq!(vacaciones.monto, d("120.00"));
        assert_eq!(vacaciones.cantidad, Some(d("3")));
        assert_eq!(vacaciones.clase, ClaseLinea::Vacaciones);
        assert_eq!(linea(&recibo, "Salario ordinario").monto, d("320.00"));
        assert_eq!(linea(&recibo, "Salario ordinario").cantidad, Some(d("8")));
        assert_eq!(recibo.total_ingresos, d("440.00"));
    }

    #[test]
    fn vacaciones_topadas_en_los_dias_pagables() {
        let mut datos = datos_base();
        datos.dias_vacaciones = d("20");
        let recibo = calcular(&datos);
        assert_eq!(linea(&recibo, "Vacaciones pagadas").monto, d("440.00"));
        assert_eq!(linea(&recibo, "Vacaciones pagadas").cantidad, Some(d("11")));
        assert_eq!(linea(&recibo, "Salario ordinario").monto, d("0.00"));
        // Con ingreso a mitad de quincena el tope son los días pagables (6).
        datos.dias_pagables = d("6");
        let recibo = calcular(&datos);
        assert_eq!(linea(&recibo, "Vacaciones pagadas").monto, d("240.00"));
        assert_eq!(recibo.total_ingresos, d("240.00"));
    }

    #[test]
    fn seis_dias_por_semana() {
        let cfg = ConfiguracionPlanilla::default().con_dias_laborables(6);
        let mut datos = datos_base();
        datos.salario_mensual = d("1040");
        datos.dias_pagables = d("13");
        let recibo = calcular_recibo(marzo(), &datos, &cfg).unwrap();
        assert_eq!(recibo.valor_dia, d("40"));
        assert_eq!(linea(&recibo, "Salario ordinario").monto, d("520.00"));
    }

    #[test]
    fn ingreso_a_mitad_de_quincena() {
        let mut datos = datos_base();
        datos.dias_pagables = d("6");
        let recibo = calcular(&datos);
        assert_eq!(linea(&recibo, "Salario ordinario").monto, d("240.00"));
        assert_eq!(linea(&recibo, "Salario ordinario").cantidad, Some(d("6")));
    }

    #[test]
    fn ingreso_despues_del_fin_da_cero() {
        let mut datos = datos_base();
        datos.dias_pagables = Decimal::ZERO;
        let recibo = calcular(&datos);
        assert_eq!(recibo.total_ingresos, d("0"));
        assert_eq!(recibo.isr, d("0"));
        assert_eq!(recibo.neto, d("0"));
    }

    #[test]
    fn ingreso_el_ultimo_dia() {
        let mut datos = datos_base();
        datos.dias_pagables = Decimal::ONE;
        assert_eq!(linea(&calcular(&datos), "Salario ordinario").monto, d("40.00"));
    }

    #[test]
    fn tardanza_y_permisos_con_valor_hora() {
        let mut datos = datos_base();
        datos.minutos_tardanza_injustificada = d("90");
        datos.horas_permiso_sin_goce = d("2");
        datos.dias_permiso_sin_goce = d("1");
        let recibo = calcular(&datos);
        assert_eq!(linea(&recibo, "Tardanza injustificada").monto, d("7.50"));
        assert_eq!(linea(&recibo, "Tardanza injustificada").cantidad, Some(d("90")));
        assert_eq!(linea(&recibo, "Tardanza injustificada").clase, ClaseLinea::Tardanza);
        assert_eq!(linea(&recibo, "Permiso sin goce (horas)").monto, d("10.00"));
        assert_eq!(linea(&recibo, "Permiso sin goce (horas)").clase, ClaseLinea::PermisoHoras);
        assert_eq!(linea(&recibo, "Permiso sin goce (días)").monto, d("40.00"));
        assert_eq!(linea(&recibo, "Permiso sin goce (días)").clase, ClaseLinea::PermisoDia);
        assert_eq!(recibo.total_descuentos, d("57.50"));
    }

    #[test]
    fn ausencia_injustificada() {
        let mut datos = datos_base();
        datos.dias_ausencia_injustificada = d("2");
        let recibo = calcular(&datos);
        assert_eq!(linea(&recibo, "Ausencia injustificada").monto, d("80.00"));
        assert_eq!(linea(&recibo, "Ausencia injustificada").clase, ClaseLinea::Ausencia);
    }

    #[test]
    fn deducciones_de_ley_sobre_la_base() {
        let recibo = calcular(&datos_base());
        assert_eq!(recibo.base_gravable, d("440.00"));
        assert_eq!(recibo.css, d("42.90"));
        assert_eq!(recibo.seguro_educativo, d("5.50"));
        assert_eq!(recibo.isr, d("2.54"));
        assert_eq!(recibo.neto, d("389.06"));
        let clases: Vec<_> = recibo.lineas.iter().map(|l| l.clase).collect();
        assert_eq!(clases, [ClaseLinea::SalarioOrdinario, ClaseLinea::Css, ClaseLinea::SeguroEducativo, ClaseLinea::Isr]);
    }

    #[test]
    fn isr_prorrateado() {
        let mut datos = datos_base();
        datos.dias_pagables = d("6");
        // 2.5384… × 6 / 11 = 1.3846… → 1.38
        assert_eq!(calcular(&datos).isr, d("1.38"));
    }

    #[test]
    fn bonos_gravables_sin_tocar_isr() {
        let mut datos = datos_base();
        datos.bonos = vec![BonoCalculo { concepto: "Puntualidad".into(), monto: d("50") }];
        let recibo = calcular(&datos);
        let bonos = linea(&recibo, "Bonos");
        assert_eq!(bonos.monto, d("50.00"));
        assert_eq!(bonos.tipo, TipoLinea::Ingreso);
        assert_eq!(bonos.clase, ClaseLinea::Bonos);
        let detalle = bonos.detalle.as_ref().unwrap();
        assert_eq!(detalle[0]["concepto"], "Puntualidad");
        assert_eq!(detalle.as_array().unwrap().len(), 1);
        assert_eq!(recibo.base_gravable, d("490.00"));
        assert_eq!(recibo.css, d("47.78"));
        assert_eq!(recibo.seguro_educativo, d("6.13"));
        assert_eq!(recibo.isr, d("2.54"));
    }

    #[test]
    fn horas_extra_suman_a_ingresos() {
        let mut datos = datos_base();
        datos.monto_horas_extra = d("42.50");
        datos.horas_extra = d("6");
        let recibo = calcular(&datos);
        let extra = linea(&recibo, "Horas extra");
        assert_eq!((extra.monto, extra.clase, extra.cantidad), (d("42.50"), ClaseLinea::HorasExtra, Some(d("6"))));
        assert_eq!(recibo.total_ingresos, d("482.50"));
    }

    #[test]
    fn ajuste_positivo_y_negativo() {
        let mut datos = datos_base();
        let original = Quincena::nueva(2027, 2, MitadMes::Segunda).unwrap();
        datos.ajustes_quincena_anterior = vec![
            AjusteQuincenaAnterior { quincena_original: original, concepto: "Horas extra".into(), monto: d("20") },
            AjusteQuincenaAnterior { quincena_original: original, concepto: "Ausencia injustificada".into(), monto: d("-40") },
            AjusteQuincenaAnterior { quincena_original: original, concepto: "Nada".into(), monto: Decimal::ZERO },
        ];
        let recibo = calcular(&datos);
        let positivo = linea(&recibo, "Ajuste de quincena anterior (16–28 feb 2027): Horas extra");
        assert_eq!((positivo.tipo, positivo.clase, positivo.monto), (TipoLinea::Ingreso, ClaseLinea::Ajuste, d("20.00")));
        let negativo = linea(&recibo, "Ajuste de quincena anterior (16–28 feb 2027): Ausencia injustificada");
        assert_eq!((negativo.tipo, negativo.clase, negativo.monto), (TipoLinea::Descuento, ClaseLinea::Ajuste, d("40.00")));
        assert!(recibo.lineas.iter().all(|l| !l.concepto.ends_with("Nada")));
        assert_eq!(recibo.base_gravable, d("420.00"));
    }

    #[test]
    fn otra_configuracion_cambia_el_resultado() {
        let cfg = ConfiguracionPlanilla { porcentaje_css: d("0.10"), ..cfg_cinco_dias() };
        let recibo = calcular_recibo(marzo(), &datos_base(), &cfg).unwrap();
        assert_eq!(recibo.css, d("44.00"));
    }

    #[test]
    fn salario_bajo_no_tiene_linea_de_isr() {
        let mut datos = datos_base();
        datos.salario_mensual = d("800");
        let recibo = calcular(&datos);
        assert_eq!(recibo.isr, d("0"));
        assert!(recibo.lineas.iter().all(|l| l.clase != ClaseLinea::Isr));
    }

    fn codigo(resultado: Result<ReciboCalculado, ErrorApi>) -> &'static str {
        match resultado {
            Err(ErrorApi::Validacion { codigo, .. }) => codigo,
            otro => panic!("se esperaba un error de validación, llegó {otro:?}"),
        }
    }

    #[test]
    fn dias_pagables_fuera_de_rango_se_rechazan() {
        let cfg = cfg_cinco_dias();
        let mut datos = datos_base();
        datos.dias_pagables = d("12");
        assert_eq!(codigo(calcular_recibo(marzo(), &datos, &cfg)), "cantidad_invalida");
        let mut datos = datos_base();
        datos.dias_pagables = d("-1");
        assert_eq!(codigo(calcular_recibo(marzo(), &datos, &cfg)), "cantidad_invalida");
        let mut datos = datos_base();
        datos.dias_vacaciones = d("-1");
        assert_eq!(codigo(calcular_recibo(marzo(), &datos, &cfg)), "cantidad_invalida");
    }

    #[test]
    fn datos_invalidos_se_rechazan() {
        let cfg = cfg_cinco_dias();
        let mut datos = datos_base();
        datos.salario_mensual = d("-1");
        assert_eq!(codigo(calcular_recibo(marzo(), &datos, &cfg)), "salario_invalido");
        let mut datos = datos_base();
        datos.horas_jornada = Decimal::ZERO;
        assert_eq!(codigo(calcular_recibo(marzo(), &datos, &cfg)), "jornada_invalida");
        let mut datos = datos_base();
        datos.minutos_tardanza_injustificada = d("-5");
        assert_eq!(codigo(calcular_recibo(marzo(), &datos, &cfg)), "cantidad_invalida");
        let mut datos = datos_base();
        datos.bonos = vec![BonoCalculo { concepto: "x".into(), monto: d("-1") }];
        assert_eq!(codigo(calcular_recibo(marzo(), &datos, &cfg)), "cantidad_invalida");
    }

    #[test]
    fn recibo_se_serializa_con_tipos_y_clases_en_snake_case() {
        let json = serde_json::to_value(calcular(&datos_base())).unwrap();
        assert_eq!(json["quincena"]["mitad"], "primera");
        assert_eq!(json["lineas"][0]["tipo"], "ingreso");
        assert_eq!(json["lineas"][0]["clase"], "salario_ordinario");
        assert_eq!(json["lineas"][1]["clase"], "css");
    }
}
