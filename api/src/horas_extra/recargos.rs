//! Patrón Estrategia (por configuración): los factores de recargo de horas extra (art. 33, art. 36,
//! domingo/descanso y feriado) viven en un objeto de datos que RRHH puede cambiar. El cálculo los
//! recibe inyectados y no tiene números fijos en el código.

use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use super::calculo::TipoDia;
use super::jornada::{Periodo, TipoJornada};

/// Todos los valores de recargo configurables por RRHH.
// `serde(default)`: un campo agregado después no debe hacer fallar la lectura del JSON guardado (daría 500 siempre).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ConfiguracionRecargos {
    /// Art. 33, jornada diurna: factor de la hora extra en período diurno.
    pub diurna_periodo_diurno: Decimal,
    /// Art. 33, jornada diurna: factor de la hora extra en período nocturno.
    pub diurna_periodo_nocturno: Decimal,
    /// Art. 33, jornada mixta iniciada de día: factor en período diurno.
    pub mixta_iniciada_de_dia_periodo_diurno: Decimal,
    /// Art. 33, jornada mixta iniciada de día: factor en período nocturno.
    pub mixta_iniciada_de_dia_periodo_nocturno: Decimal,
    /// Art. 33, jornada mixta iniciada de noche: factor en período diurno.
    pub mixta_iniciada_de_noche_periodo_diurno: Decimal,
    /// Art. 33, jornada mixta iniciada de noche: factor en período nocturno.
    pub mixta_iniciada_de_noche_periodo_nocturno: Decimal,
    /// Art. 33, jornada nocturna: factor en período diurno.
    pub nocturna_periodo_diurno: Decimal,
    /// Art. 33, jornada nocturna: factor en período nocturno.
    pub nocturna_periodo_nocturno: Decimal,
    /// Recargo que se suma si la hora extra cae en domingo o día no laborable (0.50 = 50 %).
    pub recargo_descanso_o_domingo: Decimal,
    /// Recargo que se suma si la hora extra cae en feriado (1.50 = 150 %).
    pub recargo_feriado: Decimal,
    /// Factor adicional para las horas que pasan del tope del art. 36.
    pub factor_exceso_art36: Decimal,
    /// Tope diario de horas extra (art. 36).
    pub tope_diario_horas: Decimal,
    /// Tope semanal de horas extra, de lunes a domingo (art. 36).
    pub tope_semanal_horas: Decimal,
}

impl Default for ConfiguracionRecargos {
    /// Valores del Código de Trabajo de Panamá que trae la app de fábrica.
    fn default() -> Self {
        Self {
            diurna_periodo_diurno: Decimal::new(125, 2),
            diurna_periodo_nocturno: Decimal::new(150, 2),
            mixta_iniciada_de_dia_periodo_diurno: Decimal::new(150, 2),
            mixta_iniciada_de_dia_periodo_nocturno: Decimal::new(150, 2),
            mixta_iniciada_de_noche_periodo_diurno: Decimal::new(175, 2),
            mixta_iniciada_de_noche_periodo_nocturno: Decimal::new(175, 2),
            nocturna_periodo_diurno: Decimal::new(175, 2),
            nocturna_periodo_nocturno: Decimal::new(175, 2),
            recargo_descanso_o_domingo: Decimal::new(50, 2),
            recargo_feriado: Decimal::new(150, 2),
            factor_exceso_art36: Decimal::new(175, 2),
            tope_diario_horas: Decimal::from(3),
            tope_semanal_horas: Decimal::from(9),
        }
    }
}

impl ConfiguracionRecargos {
    /// Factor del art. 33 según la jornada que se prolonga y el período en que cae la hora extra.
    pub fn factor_art33(&self, tipo: TipoJornada, periodo: Periodo) -> Decimal {
        match (tipo, periodo) {
            (TipoJornada::Diurna, Periodo::Diurno) => self.diurna_periodo_diurno,
            (TipoJornada::Diurna, Periodo::Nocturno) => self.diurna_periodo_nocturno,
            (TipoJornada::MixtaIniciadaDeDia, Periodo::Diurno) => self.mixta_iniciada_de_dia_periodo_diurno,
            (TipoJornada::MixtaIniciadaDeDia, Periodo::Nocturno) => self.mixta_iniciada_de_dia_periodo_nocturno,
            (TipoJornada::MixtaIniciadaDeNoche, Periodo::Diurno) => self.mixta_iniciada_de_noche_periodo_diurno,
            (TipoJornada::MixtaIniciadaDeNoche, Periodo::Nocturno) => self.mixta_iniciada_de_noche_periodo_nocturno,
            (TipoJornada::Nocturna, Periodo::Diurno) => self.nocturna_periodo_diurno,
            (TipoJornada::Nocturna, Periodo::Nocturno) => self.nocturna_periodo_nocturno,
        }
    }

    /// Recargo adicional del tipo de día: 0 laborable, el de descanso/domingo o el de feriado.
    pub fn recargo_del_dia(&self, tipo_dia: TipoDia) -> Decimal {
        match tipo_dia {
            TipoDia::Laborable => Decimal::ZERO,
            TipoDia::DescansoODomingo => self.recargo_descanso_o_domingo,
            TipoDia::Feriado => self.recargo_feriado,
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::str::FromStr;

    fn d(texto: &str) -> Decimal {
        Decimal::from_str(texto).unwrap()
    }

    #[test]
    fn valores_por_defecto_del_art_33() {
        let config = ConfiguracionRecargos::default();
        assert_eq!(config.factor_art33(TipoJornada::Diurna, Periodo::Diurno), d("1.25"));
        assert_eq!(config.factor_art33(TipoJornada::Diurna, Periodo::Nocturno), d("1.50"));
        assert_eq!(config.factor_art33(TipoJornada::MixtaIniciadaDeDia, Periodo::Diurno), d("1.50"));
        assert_eq!(config.factor_art33(TipoJornada::MixtaIniciadaDeDia, Periodo::Nocturno), d("1.50"));
        assert_eq!(config.factor_art33(TipoJornada::MixtaIniciadaDeNoche, Periodo::Diurno), d("1.75"));
        assert_eq!(config.factor_art33(TipoJornada::MixtaIniciadaDeNoche, Periodo::Nocturno), d("1.75"));
        assert_eq!(config.factor_art33(TipoJornada::Nocturna, Periodo::Diurno), d("1.75"));
        assert_eq!(config.factor_art33(TipoJornada::Nocturna, Periodo::Nocturno), d("1.75"));
    }

    #[test]
    fn valores_por_defecto_de_dia_y_art_36() {
        let config = ConfiguracionRecargos::default();
        assert_eq!(config.recargo_del_dia(TipoDia::Laborable), d("0"));
        assert_eq!(config.recargo_del_dia(TipoDia::DescansoODomingo), d("0.50"));
        assert_eq!(config.recargo_del_dia(TipoDia::Feriado), d("1.50"));
        assert_eq!(config.factor_exceso_art36, d("1.75"));
        assert_eq!(config.tope_diario_horas, d("3"));
        assert_eq!(config.tope_semanal_horas, d("9"));
    }

    #[test]
    fn un_cambio_en_la_configuracion_cambia_el_factor() {
        let config = ConfiguracionRecargos { diurna_periodo_diurno: d("1.30"), ..Default::default() };
        assert_eq!(config.factor_art33(TipoJornada::Diurna, Periodo::Diurno), d("1.30"));
    }

    #[test]
    fn la_configuracion_se_guarda_y_se_lee_como_json_sin_perder_valores() {
        let config = ConfiguracionRecargos::default();
        let json = serde_json::to_string(&config).unwrap();
        let leida: ConfiguracionRecargos = serde_json::from_str(&json).unwrap();
        assert_eq!(leida, config);
    }

    #[test]
    fn json_sin_algun_campo_usa_el_valor_de_fabrica() {
        let mut json = serde_json::to_value(ConfiguracionRecargos { recargo_feriado: d("2.00"), ..Default::default() }).unwrap();
        json.as_object_mut().unwrap().remove("tope_semanal_horas");
        let leida: ConfiguracionRecargos = serde_json::from_value(json).unwrap();
        assert_eq!(leida.tope_semanal_horas, ConfiguracionRecargos::default().tope_semanal_horas);
        assert_eq!(leida.recargo_feriado, d("2.00"));
    }
}
