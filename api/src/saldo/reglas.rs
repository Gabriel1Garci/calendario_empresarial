//! Patrón Reglas de dominio puras: la fórmula del saldo de vacaciones y sus validaciones, sin base de datos ni HTTP,
//! para probarlas con números exactos. Saldo = días desde el ingreso / 11 − vacaciones aprobadas + ajustes.

use chrono::NaiveDate;
use rust_decimal::prelude::ToPrimitive;
use rust_decimal::Decimal;
use serde::Serialize;

use crate::error::ErrorApi;

/// Se acumula 1 día de vacaciones por cada 11 días calendario desde el ingreso.
pub const DIAS_POR_DIA_ACUMULADO: i64 = 11;

/// Máximo (en valor absoluto) de un ajuste manual.
const MAXIMO_AJUSTE: i64 = 365;

/// Saldo calculado de una persona; los decimales no están redondeados.
#[derive(Clone, Debug, PartialEq)]
pub struct Saldo {
    pub acumulados: Decimal,
    pub tomados: Decimal,
    pub en_tramite: Decimal,
    pub ajustes: Decimal,
    pub disponibles: Decimal,
}

/// Advertencia que se muestra al pedir vacaciones: lo que hay, lo que se pide y cómo quedaría (enteros).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct AvisoSaldo {
    pub saldo_actual: i64,
    pub dias_solicitados: i64,
    pub saldo_resultante: i64,
    pub negativo: bool,
}

/// Cantidad de días calendario entre dos fechas, ambas incluidas (un solo día = 1).
pub fn dias_calendario(inicio: NaiveDate, fin: NaiveDate) -> i64 {
    (fin - inicio).num_days() + 1
}

/// Días acumulados hasta hoy; sin fecha de ingreso, con ingreso futuro o el mismo día, es 0. No se redondea.
pub fn acumulados(fecha_ingreso: Option<NaiveDate>, hoy: NaiveDate) -> Decimal {
    match fecha_ingreso {
        Some(ingreso) if ingreso < hoy => {
            Decimal::from((hoy - ingreso).num_days()) / Decimal::from(DIAS_POR_DIA_ACUMULADO)
        }
        _ => Decimal::ZERO,
    }
}

/// Aplica la fórmula: disponibles = acumulados − tomados + ajustes (lo que está en trámite no se resta).
pub fn calcular_saldo(
    fecha_ingreso: Option<NaiveDate>,
    hoy: NaiveDate,
    tomados: Decimal,
    en_tramite: Decimal,
    ajustes: Decimal,
) -> Saldo {
    let acumulados = acumulados(fecha_ingreso, hoy);
    let disponibles = acumulados - tomados + ajustes;
    Saldo { acumulados, tomados, en_tramite, ajustes, disponibles }
}

/// Pasa a días enteros redondeando hacia abajo (8.64 es 8; −6.36 es −7), para que saldo − solicitud siempre cuadre.
pub fn a_dias_enteros(dias: Decimal) -> i64 {
    let entero = dias.floor();
    // Un saldo fuera del rango de i64 es imposible con ajustes de ±365; se acota por seguridad.
    entero.to_i64().unwrap_or(if entero.is_sign_negative() { i64::MIN } else { i64::MAX })
}

/// Deja el decimal con máximo 2 decimales y sin ceros sobrantes ("8.64", "8").
pub fn redondear(dias: Decimal) -> Decimal {
    dias.round_dp(2).normalize()
}

/// Arma la advertencia de saldo para una solicitud de `dias_solicitados` días calendario.
pub fn aviso_de_saldo(disponibles: Decimal, dias_solicitados: i64) -> AvisoSaldo {
    let saldo_actual = a_dias_enteros(disponibles);
    let saldo_resultante = saldo_actual - dias_solicitados;
    AvisoSaldo { saldo_actual, dias_solicitados, saldo_resultante, negativo: saldo_resultante < 0 }
}

/// Un ajuste debe ser distinto de 0, de −365 a 365 y con máximo 2 decimales.
pub fn validar_dias_de_ajuste(dias: Decimal) -> Result<Decimal, ErrorApi> {
    if dias.is_zero() || dias.abs() > Decimal::from(MAXIMO_AJUSTE) || dias.normalize().scale() > 2 {
        return Err(ErrorApi::Validacion {
            codigo: "dias_invalidos",
            mensaje: "Los días deben ser distintos de 0, entre −365 y 365, con máximo 2 decimales.".into(),
        });
    }
    Ok(dias)
}

/// La fecha de ingreso no puede ser futura ni anterior a 1950.
pub fn validar_fecha_ingreso(fecha: NaiveDate, hoy: NaiveDate) -> Result<NaiveDate, ErrorApi> {
    let primera_valida = NaiveDate::from_ymd_opt(1950, 1, 1).expect("fecha fija válida");
    if fecha > hoy || fecha < primera_valida {
        return Err(ErrorApi::Validacion {
            codigo: "fecha_ingreso_invalida",
            mensaje: "La fecha de ingreso no puede ser futura ni anterior a 1950.".into(),
        });
    }
    Ok(fecha)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::str::FromStr;

    fn fecha(anio: i32, mes: u32, dia: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(anio, mes, dia).unwrap()
    }

    fn dec(texto: &str) -> Decimal {
        Decimal::from_str(texto).unwrap()
    }

    /// Fecha de ingreso que queda `dias` días antes de `hoy`.
    fn ingreso_hace(dias: i64, hoy: NaiveDate) -> Option<NaiveDate> {
        Some(hoy - chrono::Duration::days(dias))
    }

    #[test]
    fn acumula_un_dia_cada_once() {
        let hoy = fecha(2027, 6, 1);
        assert_eq!(acumulados(ingreso_hace(0, hoy), hoy), Decimal::ZERO);
        let diez = acumulados(ingreso_hace(10, hoy), hoy);
        assert!(diez > dec("0.909") && diez < dec("0.910"), "{diez}");
        assert_eq!(acumulados(ingreso_hace(11, hoy), hoy), Decimal::ONE);
        assert_eq!(acumulados(ingreso_hace(330, hoy), hoy), Decimal::from(30));
    }

    #[test]
    fn sin_fecha_o_futura_no_acumula() {
        let hoy = fecha(2027, 6, 1);
        assert_eq!(acumulados(None, hoy), Decimal::ZERO);
        assert_eq!(acumulados(Some(fecha(2027, 6, 2)), hoy), Decimal::ZERO);
    }

    #[test]
    fn dias_calendario_incluye_fin_de_semana_y_ambos_extremos() {
        assert_eq!(dias_calendario(fecha(2027, 3, 1), fecha(2027, 3, 7)), 7);
        assert_eq!(dias_calendario(fecha(2027, 3, 1), fecha(2027, 3, 1)), 1);
    }

    #[test]
    fn formula_completa() {
        let hoy = fecha(2027, 6, 1);
        let saldo = calcular_saldo(ingreso_hace(330, hoy), hoy, dec("10"), dec("5"), dec("2.5"));
        assert_eq!(saldo.disponibles, dec("22.5"));
        assert_eq!(saldo.acumulados, dec("30"));
        assert_eq!(saldo.en_tramite, dec("5"));
    }

    #[test]
    fn aviso_redondea_hacia_abajo() {
        let aviso = aviso_de_saldo(dec("8.64"), 15);
        assert_eq!((aviso.saldo_actual, aviso.dias_solicitados, aviso.saldo_resultante, aviso.negativo), (8, 15, -7, true));
        let aviso = aviso_de_saldo(dec("15"), 15);
        assert_eq!((aviso.saldo_actual, aviso.saldo_resultante, aviso.negativo), (15, 0, false));
        let aviso = aviso_de_saldo(dec("-0.5"), 1);
        assert_eq!((aviso.saldo_actual, aviso.dias_solicitados, aviso.saldo_resultante, aviso.negativo), (-1, 1, -2, true));
    }

    #[test]
    fn ajuste_valido_e_invalido() {
        for malo in ["0", "365.01", "-365.01", "1.005"] {
            assert!(validar_dias_de_ajuste(dec(malo)).is_err(), "{malo} debía fallar");
        }
        for bueno in ["-3", "12.5", "365"] {
            assert!(validar_dias_de_ajuste(dec(bueno)).is_ok(), "{bueno} debía pasar");
        }
    }

    #[test]
    fn fecha_de_ingreso_valida_e_invalida() {
        let hoy = fecha(2027, 6, 1);
        assert!(validar_fecha_ingreso(hoy, hoy).is_ok());
        assert!(validar_fecha_ingreso(fecha(1950, 1, 1), hoy).is_ok());
        assert!(validar_fecha_ingreso(fecha(2027, 6, 2), hoy).is_err());
        assert!(validar_fecha_ingreso(fecha(1949, 12, 31), hoy).is_err());
    }

    #[test]
    fn redondear_normaliza() {
        assert_eq!(redondear(dec("8.6363")).to_string(), "8.64");
        assert_eq!(redondear(dec("8.00")).to_string(), "8");
    }
}
