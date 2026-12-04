//! Días pagables de una quincena según el horario vigente de la persona y su fecha de ingreso.
//! Patrón Reglas puras: sin base de datos; los horarios llegan ya cargados.

use chrono::{Datelike, NaiveDate};
use rust_decimal::Decimal;

use super::quincena::Quincena;
use crate::solicitudes::reglas::{horario_en, HorarioVigencia};

/// Fechas de `desde` a `hasta` (ambas incluidas) que son laborables según el horario vigente en cada fecha; los feriados cuentan.
pub fn fechas_laborables_entre(desde: NaiveDate, hasta: NaiveDate, horarios: &[HorarioVigencia]) -> Vec<NaiveDate> {
    desde
        .iter_days()
        .take_while(|fecha| *fecha <= hasta)
        .filter(|fecha| horario_en(horarios, *fecha).is_some_and(|horario| horario.dias_laborables.contains(&fecha.weekday())))
        .collect()
}

/// Cuántos días de `desde` a `hasta` (ambos incluidos) son laborables según el horario vigente en cada fecha; los feriados cuentan.
pub fn dias_laborables_entre(desde: NaiveDate, hasta: NaiveDate, horarios: &[HorarioVigencia]) -> u32 {
    fechas_laborables_entre(desde, hasta, horarios).len() as u32
}

/// Días que se pagan de la quincena: todos si ya trabajaba al inicio, ninguno si ingresa después del fin y,
/// si ingresa en medio, los laborables desde el ingreso (sin pasar de `dias_por_quincena`).
pub fn dias_pagables(
    quincena: Quincena,
    ingreso: Option<NaiveDate>,
    horarios: &[HorarioVigencia],
    dias_por_quincena: Decimal,
) -> Decimal {
    match ingreso {
        None => dias_por_quincena,
        Some(ingreso) if ingreso <= quincena.inicio() => dias_por_quincena,
        Some(ingreso) if ingreso > quincena.fin() => Decimal::ZERO,
        Some(ingreso) => {
            Decimal::from(dias_laborables_entre(ingreso, quincena.fin(), horarios)).min(dias_por_quincena)
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::planilla::quincena::MitadMes;
    use chrono::{NaiveTime, Weekday};

    fn fecha(anio: i32, mes: u32, dia: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(anio, mes, dia).unwrap()
    }

    fn horario(desde: NaiveDate, dias: &[Weekday]) -> HorarioVigencia {
        HorarioVigencia {
            vigente_desde: desde,
            dias_laborables: dias.to_vec(),
            entrada: NaiveTime::from_hms_opt(8, 0, 0).unwrap(),
            salida: NaiveTime::from_hms_opt(17, 0, 0).unwrap(),
        }
    }

    fn lunes_a_viernes() -> Vec<HorarioVigencia> {
        vec![horario(fecha(2020, 1, 1), &[Weekday::Mon, Weekday::Tue, Weekday::Wed, Weekday::Thu, Weekday::Fri])]
    }

    fn marzo_primera() -> Quincena {
        Quincena::nueva(2027, 3, MitadMes::Primera).unwrap()
    }

    #[test]
    fn la_quincena_de_marzo_tiene_11_laborables() {
        assert_eq!(dias_laborables_entre(fecha(2027, 3, 1), fecha(2027, 3, 15), &lunes_a_viernes()), 11);
    }

    #[test]
    fn el_horario_vigente_cambia_a_mitad_del_rango() {
        let horarios = vec![
            horario(fecha(2020, 1, 1), &[Weekday::Mon, Weekday::Tue, Weekday::Wed, Weekday::Thu, Weekday::Fri]),
            horario(fecha(2027, 3, 8), &[Weekday::Mon]),
        ];
        // 1–5 mar: 5 días; 8–15 mar con solo lunes: 8 y 15 = 2 días.
        assert_eq!(dias_laborables_entre(fecha(2027, 3, 1), fecha(2027, 3, 15), &horarios), 7);
    }

    #[test]
    fn sin_ingreso_o_ingreso_previo_paga_la_quincena_completa() {
        let quince = Decimal::from(11);
        assert_eq!(dias_pagables(marzo_primera(), None, &lunes_a_viernes(), quince), quince);
        assert_eq!(dias_pagables(marzo_primera(), Some(fecha(2027, 3, 1)), &lunes_a_viernes(), quince), quince);
        assert_eq!(dias_pagables(marzo_primera(), Some(fecha(2020, 5, 5)), &lunes_a_viernes(), quince), quince);
    }

    #[test]
    fn ingreso_a_mitad_de_quincena() {
        let dias = dias_pagables(marzo_primera(), Some(fecha(2027, 3, 8)), &lunes_a_viernes(), Decimal::from(11));
        assert_eq!(dias, Decimal::from(6));
    }

    #[test]
    fn ingreso_despues_del_fin_da_cero() {
        let dias = dias_pagables(marzo_primera(), Some(fecha(2027, 3, 16)), &lunes_a_viernes(), Decimal::from(11));
        assert_eq!(dias, Decimal::ZERO);
    }

    #[test]
    fn ingreso_el_ultimo_dia() {
        let dias = dias_pagables(marzo_primera(), Some(fecha(2027, 3, 15)), &lunes_a_viernes(), Decimal::from(11));
        assert_eq!(dias, Decimal::ONE);
    }

    #[test]
    fn feriado_entre_semana_cuenta_como_pagable() {
        // El martes 2026-11-03 es feriado en Panamá. La función no recibe feriados (no se restan), así que la
        // quincena 1–15 nov 2026 cuenta sus 10 días de lunes a viernes, incluido ese martes.
        let horarios = lunes_a_viernes();
        assert_eq!(dias_laborables_entre(fecha(2026, 11, 3), fecha(2026, 11, 3), &horarios), 1);
        let noviembre = Quincena::nueva(2026, 11, MitadMes::Primera).unwrap();
        assert_eq!(dias_laborables_entre(noviembre.inicio(), noviembre.fin(), &horarios), 10);
        assert_eq!(dias_pagables(noviembre, Some(fecha(2026, 11, 3)), &horarios, Decimal::from(11)), Decimal::from(9));
    }

    #[test]
    fn el_tope_es_dias_por_quincena() {
        let dias = dias_pagables(marzo_primera(), Some(fecha(2027, 3, 2)), &lunes_a_viernes(), Decimal::from(5));
        assert_eq!(dias, Decimal::from(5));
    }
}
