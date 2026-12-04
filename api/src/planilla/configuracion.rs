//! Parámetros configurables de la planilla (valores base, porcentajes de ley y tabla de ISR).
//! Patrón Objeto de Configuración: todas las fórmulas [A confirmar] leen sus números de aquí.

use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use crate::error::ErrorApi;
use crate::horas_extra::reglas::dias_por_mes;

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
    /// CSS del XIII mes, como fracción (0.0725 = 7.25 %).
    #[serde(default = "css_decimo_por_defecto")]
    pub porcentaje_css_decimo: Decimal,
    /// Seguro Educativo del XIII mes, como fracción.
    #[serde(default)]
    pub porcentaje_seguro_educativo_decimo: Decimal,
    /// ISR fijo del XIII mes, como fracción.
    #[serde(default)]
    pub porcentaje_isr_decimo: Decimal,
    #[serde(default = "empresa_nombre_por_defecto")]
    pub empresa_nombre: String,
    #[serde(default)]
    pub empresa_ruc: String,
}

fn css_decimo_por_defecto() -> Decimal {
    Decimal::new(725, 4)
}

fn empresa_nombre_por_defecto() -> String {
    "Gestio Libre S.A.".into()
}

impl ConfiguracionPlanilla {
    /// Copia de la configuración con los días por mes y por quincena que corresponden a los días laborables por semana.
    pub fn con_dias_laborables(&self, dias_por_semana: usize) -> Self {
        let dias_mes = dias_por_mes(dias_por_semana);
        ConfiguracionPlanilla { dias_por_mes: dias_mes, dias_por_quincena: dias_mes / Decimal::from(2), ..self.clone() }
    }

    /// Valida porcentajes (fracciones) entre 0 y 1, valores positivos y una tabla de ISR ordenada y sin huecos.
    pub fn validar(&self) -> Result<(), ErrorApi> {
        let invalida = |mensaje: &str| ErrorApi::Validacion { codigo: "configuracion_invalida", mensaje: mensaje.into() };
        let porcentajes = [
            self.porcentaje_css,
            self.porcentaje_seguro_educativo,
            self.porcentaje_css_decimo,
            self.porcentaje_seguro_educativo_decimo,
            self.porcentaje_isr_decimo,
        ];
        if porcentajes.iter().any(|p| *p < Decimal::ZERO || *p > Decimal::ONE) {
            return Err(invalida("Los porcentajes deben estar entre 0 y 1."));
        }
        let positivos = [self.dias_por_mes, self.dias_por_quincena, self.meses_proyeccion_isr, self.quincenas_por_anio];
        if positivos.iter().any(|valor| *valor <= Decimal::ZERO) {
            return Err(invalida("Los días, meses y quincenas deben ser mayores que cero."));
        }
        let tabla = &self.tabla_isr;
        let ordenada = !tabla.is_empty()
            && tabla.iter().enumerate().all(|(i, tramo)| {
                let es_ultimo = i + 1 == tabla.len();
                let cierre_valido = match tramo.hasta {
                    Some(hasta) => hasta > tramo.desde && !es_ultimo && tabla[i + 1].desde == hasta,
                    None => es_ultimo,
                };
                cierre_valido && tramo.base >= Decimal::ZERO && (Decimal::ZERO..=Decimal::ONE).contains(&tramo.porcentaje)
            });
        if !ordenada {
            return Err(invalida("La tabla de ISR debe estar ordenada, sin huecos y con el último tramo sin límite."));
        }
        Ok(())
    }
}

impl Default for ConfiguracionPlanilla {
    /// Valores del diseño §6.6: CSS 9.75 %, SE 1.25 %, ISR con 13 meses / 26 quincenas. Los 30 días/mes y 15 días/quincena
    /// son solo un valor de partida: `con_dias_laborables` los reemplaza según el horario de cada persona.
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
            porcentaje_css_decimo: css_decimo_por_defecto(),
            porcentaje_seguro_educativo_decimo: Decimal::ZERO,
            porcentaje_isr_decimo: Decimal::ZERO,
            empresa_nombre: empresa_nombre_por_defecto(),
            empresa_ruc: String::new(),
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
    fn configuracion_vieja_sin_campos_nuevos_se_lee() {
        let mut json = serde_json::to_value(ConfiguracionPlanilla::default()).unwrap();
        let objeto = json.as_object_mut().unwrap();
        for campo in [
            "porcentaje_css_decimo",
            "porcentaje_seguro_educativo_decimo",
            "porcentaje_isr_decimo",
            "empresa_nombre",
            "empresa_ruc",
        ] {
            objeto.remove(campo);
        }
        let cfg: ConfiguracionPlanilla = serde_json::from_value(json).unwrap();
        assert_eq!(cfg.porcentaje_css_decimo, Decimal::from_str("0.0725").unwrap());
        assert_eq!(cfg.porcentaje_seguro_educativo_decimo, Decimal::ZERO);
        assert_eq!(cfg.porcentaje_isr_decimo, Decimal::ZERO);
        assert_eq!(cfg.empresa_nombre, "Gestio Libre S.A.");
        assert_eq!(cfg.empresa_ruc, "");
    }

    #[test]
    fn configuracion_invalida() {
        assert!(ConfiguracionPlanilla::default().validar().is_ok());
        let con = |cambio: fn(&mut ConfiguracionPlanilla)| {
            let mut cfg = ConfiguracionPlanilla::default();
            cambio(&mut cfg);
            cfg.validar().is_err()
        };
        assert!(con(|c| c.porcentaje_css = Decimal::from(2)));
        assert!(con(|c| c.porcentaje_isr_decimo = Decimal::from(-1)));
        assert!(con(|c| c.tabla_isr[1].desde = Decimal::from(12_000)), "hueco entre tramos");
        assert!(con(|c| c.tabla_isr.swap(0, 1)), "desordenada");
        assert!(con(|c| c.tabla_isr.clear()));
        assert!(con(|c| c.porcentaje_seguro_educativo = Decimal::from(2)));
        assert!(con(|c| c.tabla_isr[1].porcentaje = Decimal::from(15)), "porcentaje de tramo mayor que 1");
        assert!(con(|c| c.dias_por_mes = Decimal::ZERO));
        assert!(con(|c| c.dias_por_quincena = Decimal::ZERO));
        assert!(con(|c| c.meses_proyeccion_isr = Decimal::ZERO));
        assert!(con(|c| c.quincenas_por_anio = Decimal::ZERO));
        assert!(con(|c| c.tabla_isr[2].hasta = Some(Decimal::from(90_000))), "el último debe quedar abierto");
    }

    #[test]
    fn dias_laborables_fijan_dias_por_mes_y_quincena() {
        let seis = ConfiguracionPlanilla::default().con_dias_laborables(6);
        assert_eq!((seis.dias_por_mes, seis.dias_por_quincena), (Decimal::from(26), Decimal::from(13)));
        let cinco = ConfiguracionPlanilla::default().con_dias_laborables(5);
        assert_eq!((cinco.dias_por_mes, cinco.dias_por_quincena), (Decimal::from(22), Decimal::from(11)));
    }

    #[test]
    fn se_serializa_y_deserializa_sin_perder_valores() {
        let cfg = ConfiguracionPlanilla::default();
        let json = serde_json::to_string(&cfg).unwrap();
        let de_vuelta: ConfiguracionPlanilla = serde_json::from_str(&json).unwrap();
        assert_eq!(cfg, de_vuelta);
    }
}
