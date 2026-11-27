//! Parámetros configurables de la planilla (valores base, porcentajes de ley y tabla de ISR).
//! Patrón Objeto de Configuración: todas las fórmulas [A confirmar] leen sus números de aquí.

use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

/// Un tramo de la tabla anual de ISR: impuesto = base + porcentaje × (renta − desde).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TramoIsr {
    pub desde: Decimal,
    /// `None` significa "sin límite superior".
    pub hasta: Option<Decimal>,
    pub base: Decimal,
    pub porcentaje: Decimal,
}

/// Configuración usada para calcular una quincena; se copia en la quincena al cerrarla.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConfiguracionPlanilla {
    pub dias_por_mes: Decimal,
    pub dias_por_quincena: Decimal,
    pub porcentaje_css: Decimal,
    pub porcentaje_seguro_educativo: Decimal,
    pub meses_proyeccion_isr: Decimal,
    pub quincenas_por_anio: Decimal,
    pub tabla_isr: Vec<TramoIsr>,
}

impl Default for ConfiguracionPlanilla {
    /// Valores del diseño §6.6: 30 días/mes, 15 días/quincena, CSS 9.75 %, SE 1.25 %, ISR con 13 meses / 26 quincenas.
    fn default() -> Self {
        ConfiguracionPlanilla {
            dias_por_mes: Decimal::from(30),
            dias_por_quincena: Decimal::from(15),
            porcentaje_css: Decimal::new(975, 4),
            porcentaje_seguro_educativo: Decimal::new(125, 4),
            meses_proyeccion_isr: Decimal::from(13),
            quincenas_por_anio: Decimal::from(26),
            tabla_isr: vec![
                TramoIsr {
                    desde: Decimal::ZERO,
                    hasta: Some(Decimal::from(11_000)),
                    base: Decimal::ZERO,
                    porcentaje: Decimal::ZERO,
                },
                TramoIsr {
                    desde: Decimal::from(11_000),
                    hasta: Some(Decimal::from(50_000)),
                    base: Decimal::ZERO,
                    porcentaje: Decimal::new(15, 2),
                },
                TramoIsr {
                    desde: Decimal::from(50_000),
                    hasta: None,
                    base: Decimal::from(5_850),
                    porcentaje: Decimal::new(25, 2),
                },
            ],
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::str::FromStr;

    #[test]
    fn valores_por_defecto_del_diseno() {
        let cfg = ConfiguracionPlanilla::default();
        assert_eq!(cfg.dias_por_mes, Decimal::from(30));
        assert_eq!(cfg.dias_por_quincena, Decimal::from(15));
        assert_eq!(cfg.porcentaje_css, Decimal::from_str("0.0975").unwrap());
        assert_eq!(cfg.porcentaje_seguro_educativo, Decimal::from_str("0.0125").unwrap());
        assert_eq!(cfg.meses_proyeccion_isr, Decimal::from(13));
        assert_eq!(cfg.quincenas_por_anio, Decimal::from(26));
        assert_eq!(cfg.tabla_isr.len(), 3);
        assert_eq!(cfg.tabla_isr[2].hasta, None);
    }

    #[test]
    fn se_serializa_y_deserializa_sin_perder_valores() {
        let cfg = ConfiguracionPlanilla::default();
        let json = serde_json::to_string(&cfg).unwrap();
        let de_vuelta: ConfiguracionPlanilla = serde_json::from_str(&json).unwrap();
        assert_eq!(cfg, de_vuelta);
    }
}
