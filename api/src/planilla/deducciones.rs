//! Deducciones de ley de la planilla: CSS, Seguro Educativo e ISR.
//! Patrón Estrategia: cada deducción implementa `DeduccionDeLey` y el cálculo del recibo las recorre sin conocerlas.

use rust_decimal::Decimal;

use super::calculo::ClaseLinea;
use super::configuracion::ConfiguracionPlanilla;

/// Estrategia común de una deducción de ley; devuelve el monto sin redondear.
pub trait DeduccionDeLey {
    /// Nombre de la deducción tal como aparece en el recibo.
    fn nombre(&self) -> &'static str;
    /// Clase de línea del recibo que produce esta deducción.
    fn clase(&self) -> ClaseLinea;
    /// Si el monto se prorratea por los días pagables de la quincena (solo el ISR).
    fn se_prorratea(&self) -> bool {
        false
    }
    /// Monto de la deducción para la quincena, sin redondear.
    fn calcular(&self, base_gravable: Decimal, salario_mensual: Decimal, cfg: &ConfiguracionPlanilla) -> Decimal;
}

/// Cuota de la Caja de Seguro Social (parte del empleado).
pub struct DeduccionCss;
/// Seguro Educativo (parte del empleado).
pub struct DeduccionSeguroEducativo;
/// Retención quincenal del Impuesto sobre la Renta.
pub struct DeduccionIsr;

impl DeduccionDeLey for DeduccionCss {
    fn nombre(&self) -> &'static str {
        "CSS"
    }
    fn clase(&self) -> ClaseLinea {
        ClaseLinea::Css
    }
    fn calcular(&self, base_gravable: Decimal, _salario_mensual: Decimal, cfg: &ConfiguracionPlanilla) -> Decimal {
        calcular_css(base_gravable, cfg)
    }
}

impl DeduccionDeLey for DeduccionSeguroEducativo {
    fn nombre(&self) -> &'static str {
        "Seguro Educativo"
    }
    fn clase(&self) -> ClaseLinea {
        ClaseLinea::SeguroEducativo
    }
    fn calcular(&self, base_gravable: Decimal, _salario_mensual: Decimal, cfg: &ConfiguracionPlanilla) -> Decimal {
        calcular_seguro_educativo(base_gravable, cfg)
    }
}

impl DeduccionDeLey for DeduccionIsr {
    fn nombre(&self) -> &'static str {
        "ISR"
    }
    fn clase(&self) -> ClaseLinea {
        ClaseLinea::Isr
    }
    fn se_prorratea(&self) -> bool {
        true
    }
    fn calcular(&self, _base_gravable: Decimal, salario_mensual: Decimal, cfg: &ConfiguracionPlanilla) -> Decimal {
        retencion_isr_quincenal(salario_mensual, cfg)
    }
}

/// Lista de deducciones de ley en el orden en que salen en el recibo: CSS, Seguro Educativo, ISR.
pub fn deducciones_de_ley() -> Vec<Box<dyn DeduccionDeLey>> {
    vec![Box::new(DeduccionCss), Box::new(DeduccionSeguroEducativo), Box::new(DeduccionIsr)]
}

/// CSS = porcentaje_css × base gravable; una base negativa no genera cuota (devuelve 0).
pub fn calcular_css(base_gravable: Decimal, cfg: &ConfiguracionPlanilla) -> Decimal {
    base_gravable.max(Decimal::ZERO) * cfg.porcentaje_css
}

/// Seguro Educativo = porcentaje_seguro_educativo × base gravable; una base negativa devuelve 0.
pub fn calcular_seguro_educativo(base_gravable: Decimal, cfg: &ConfiguracionPlanilla) -> Decimal {
    base_gravable.max(Decimal::ZERO) * cfg.porcentaje_seguro_educativo
}

/// Impuesto anual según la tabla de ISR: base del tramo + porcentaje × excedente sobre `desde`.
pub fn impuesto_anual(renta_anual: Decimal, cfg: &ConfiguracionPlanilla) -> Decimal {
    cfg.tabla_isr
        .iter()
        .find(|tramo| renta_anual > tramo.desde && tramo.hasta.is_none_or(|hasta| renta_anual <= hasta))
        .map(|tramo| tramo.base + (renta_anual - tramo.desde) * tramo.porcentaje)
        .unwrap_or(Decimal::ZERO)
}

/// Retención de ISR de la quincena = impuesto_anual(salario × meses_proyeccion) / quincenas_por_anio, sin redondear.
pub fn retencion_isr_quincenal(salario_mensual: Decimal, cfg: &ConfiguracionPlanilla) -> Decimal {
    impuesto_anual(salario_mensual * cfg.meses_proyeccion_isr, cfg) / cfg.quincenas_por_anio
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::str::FromStr;

    fn d(texto: &str) -> Decimal {
        Decimal::from_str(texto).unwrap()
    }

    #[test]
    fn isr_renta_hasta_11000_no_paga() {
        let cfg = ConfiguracionPlanilla::default();
        assert_eq!(impuesto_anual(d("11000"), &cfg), Decimal::ZERO);
        assert_eq!(impuesto_anual(d("0"), &cfg), Decimal::ZERO);
        assert_eq!(impuesto_anual(d("-5"), &cfg), Decimal::ZERO);
    }

    #[test]
    fn isr_renta_16900_paga_885() {
        // (16 900 − 11 000) × 15 % = 885
        let cfg = ConfiguracionPlanilla::default();
        assert_eq!(impuesto_anual(d("16900"), &cfg), d("885"));
    }

    #[test]
    fn isr_renta_50000_es_el_limite_del_segundo_tramo() {
        // (50 000 − 11 000) × 15 % = 5 850, igual a la base del tercer tramo.
        let cfg = ConfiguracionPlanilla::default();
        assert_eq!(impuesto_anual(d("50000"), &cfg), d("5850"));
    }

    #[test]
    fn isr_renta_60000_paga_8350() {
        // 5 850 + (60 000 − 50 000) × 25 % = 8 350
        let cfg = ConfiguracionPlanilla::default();
        assert_eq!(impuesto_anual(d("60000"), &cfg), d("8350"));
    }

    #[test]
    fn retencion_quincenal_de_salario_1300() {
        // 1300 × 13 = 16 900 → 885 / 26 = 34.0384…
        let cfg = ConfiguracionPlanilla::default();
        let retencion = retencion_isr_quincenal(d("1300"), &cfg);
        assert_eq!(retencion.round_dp(2), d("34.04"));
        assert!(retencion > d("34.038") && retencion < d("34.039"));
    }

    #[test]
    fn salario_bajo_no_retiene_isr() {
        // 800 × 13 = 10 400 ≤ 11 000
        let cfg = ConfiguracionPlanilla::default();
        assert_eq!(retencion_isr_quincenal(d("800"), &cfg), Decimal::ZERO);
    }

    #[test]
    fn css_y_seguro_educativo_sobre_650() {
        let cfg = ConfiguracionPlanilla::default();
        assert_eq!(calcular_css(d("650"), &cfg), d("63.375"));
        assert_eq!(calcular_seguro_educativo(d("650"), &cfg), d("8.125"));
    }

    #[test]
    fn base_negativa_no_genera_css_ni_seguro_educativo() {
        let cfg = ConfiguracionPlanilla::default();
        assert_eq!(calcular_css(d("-10"), &cfg), Decimal::ZERO);
        assert_eq!(calcular_seguro_educativo(d("-10"), &cfg), Decimal::ZERO);
    }

    #[test]
    fn estrategias_en_orden_del_recibo() {
        let cfg = ConfiguracionPlanilla::default();
        let estrategias = deducciones_de_ley();
        let nombres: Vec<_> = estrategias.iter().map(|e| e.nombre()).collect();
        assert_eq!(nombres, ["CSS", "Seguro Educativo", "ISR"]);
        let montos: Vec<_> = estrategias.iter().map(|e| e.calcular(d("650"), d("1300"), &cfg)).collect();
        assert_eq!(montos, [d("63.375"), d("8.125"), d("885") / d("26")]);
    }
}
