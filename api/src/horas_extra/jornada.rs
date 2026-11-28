//! Jornada de trabajo según los arts. 30 y 31 del Código de Trabajo: deduce si un horario es diurno,
//! mixto o nocturno y valida su máximo legal. Lógica pura (sin base de datos ni HTTP).

use chrono::{NaiveTime, Timelike};
use rust_decimal::Decimal;
use serde::Serialize;

use crate::error::ErrorApi;

/// Hora (0–23) en que empieza el período diurno (art. 30): 06:00.
pub const HORA_INICIO_PERIODO_DIURNO: u32 = 6;
/// Hora (0–23) en que empieza el período nocturno (art. 30): 18:00.
pub const HORA_INICIO_PERIODO_NOCTURNO: u32 = 18;
/// Máximo de minutos en período nocturno para que la jornada siga siendo mixta (3 h, art. 30).
const MAXIMO_MINUTOS_NOCTURNOS_JORNADA_MIXTA: i64 = 180;
const MINUTOS_POR_DIA: i64 = 24 * 60;

/// Tipo de jornada de un horario (arts. 30 y 31).
#[derive(Serialize, Debug, Clone, Copy, PartialEq, Eq)]
pub enum TipoJornada {
    Diurna,
    MixtaIniciadaDeDia,
    MixtaIniciadaDeNoche,
    Nocturna,
}

impl TipoJornada {
    /// Código estable (snake_case) del tipo de jornada, para guardarlo o enviarlo por la API.
    pub fn codigo(self) -> &'static str {
        match self {
            TipoJornada::Diurna => "diurna",
            TipoJornada::MixtaIniciadaDeDia => "mixta_iniciada_de_dia",
            TipoJornada::MixtaIniciadaDeNoche => "mixta_iniciada_de_noche",
            TipoJornada::Nocturna => "nocturna",
        }
    }

    /// Nombre en español del tipo de jornada, para los mensajes.
    pub fn nombre(self) -> &'static str {
        match self {
            TipoJornada::Diurna => "diurna",
            TipoJornada::MixtaIniciadaDeDia => "mixta iniciada de día",
            TipoJornada::MixtaIniciadaDeNoche => "mixta iniciada de noche",
            TipoJornada::Nocturna => "nocturna",
        }
    }
}

/// Período legal del día: diurno (06:00–18:00) o nocturno (18:00–06:00).
#[derive(Serialize, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Periodo {
    Diurno,
    Nocturno,
}

/// Dice si una hora del reloj cae en el período diurno o en el nocturno.
pub fn periodo_de_hora(hora: NaiveTime) -> Periodo {
    if (HORA_INICIO_PERIODO_DIURNO..HORA_INICIO_PERIODO_NOCTURNO).contains(&hora.hour()) {
        Periodo::Diurno
    } else {
        Periodo::Nocturno
    }
}

/// Minutos transcurridos desde la medianoche hasta esa hora.
fn minuto_del_dia(hora: NaiveTime) -> i64 {
    i64::from(hora.hour() * 60 + hora.minute())
}

/// Inicio y fin del turno en minutos desde la medianoche del día de entrada;
/// si la salida es igual o anterior a la entrada, el turno termina al día siguiente.
fn turno_en_minutos(entrada: NaiveTime, salida: NaiveTime) -> (i64, i64) {
    let inicio = minuto_del_dia(entrada);
    let mut fin = minuto_del_dia(salida);
    if fin <= inicio {
        fin += MINUTOS_POR_DIA;
    }
    (inicio, fin)
}

/// Minutos del turno que caen en período nocturno (el turno puede tocar dos días).
fn minutos_nocturnos(entrada: NaiveTime, salida: NaiveTime) -> i64 {
    let (inicio, fin) = turno_en_minutos(entrada, salida);
    let inicio_diurno = i64::from(HORA_INICIO_PERIODO_DIURNO) * 60;
    let inicio_nocturno = i64::from(HORA_INICIO_PERIODO_NOCTURNO) * 60;
    let tramos_nocturnos = [
        (0, inicio_diurno),
        (inicio_nocturno, MINUTOS_POR_DIA + inicio_diurno),
        (MINUTOS_POR_DIA + inicio_nocturno, 2 * MINUTOS_POR_DIA),
    ];
    tramos_nocturnos.iter().map(|&(desde, hasta)| (fin.min(hasta) - inicio.max(desde)).max(0)).sum()
}

/// Deduce el tipo de jornada contando cuántos minutos del turno caen en período nocturno.
pub fn deducir_tipo_jornada(entrada: NaiveTime, salida: NaiveTime) -> TipoJornada {
    let nocturnos = minutos_nocturnos(entrada, salida);
    if nocturnos == 0 {
        TipoJornada::Diurna
    } else if nocturnos <= MAXIMO_MINUTOS_NOCTURNOS_JORNADA_MIXTA {
        match periodo_de_hora(entrada) {
            Periodo::Diurno => TipoJornada::MixtaIniciadaDeDia,
            Periodo::Nocturno => TipoJornada::MixtaIniciadaDeNoche,
        }
    } else {
        TipoJornada::Nocturna
    }
}

/// Horas efectivas del turno: salida − entrada − almuerzo.
pub fn horas_efectivas(entrada: NaiveTime, salida: NaiveTime, almuerzo_minutos: u32) -> Decimal {
    let (inicio, fin) = turno_en_minutos(entrada, salida);
    let efectivos = (fin - inicio) - i64::from(almuerzo_minutos);
    (Decimal::from(efectivos) / Decimal::from(60)).normalize()
}

/// Máximo legal de horas diarias del tipo de jornada: 8 diurna, 7.5 mixta, 7 nocturna.
pub fn maximo_diario_legal(tipo: TipoJornada) -> Decimal {
    match tipo {
        TipoJornada::Diurna => Decimal::from(8),
        TipoJornada::MixtaIniciadaDeDia | TipoJornada::MixtaIniciadaDeNoche => Decimal::new(75, 1),
        TipoJornada::Nocturna => Decimal::from(7),
    }
}

/// Horas de la jornada que se usan para calcular el valor de la hora en la planilla (art. 31).
pub fn horas_de_jornada_para_planilla(tipo: TipoJornada) -> Decimal {
    maximo_diario_legal(tipo)
}

/// Valida un horario base y devuelve su tipo de jornada; lo rechaza si excede el máximo legal.
pub fn validar_horario(entrada: NaiveTime, salida: NaiveTime, almuerzo_minutos: u32) -> Result<TipoJornada, ErrorApi> {
    let efectivas = horas_efectivas(entrada, salida, almuerzo_minutos);
    if efectivas <= Decimal::ZERO {
        return Err(ErrorApi::Validacion {
            codigo: "horario_invalido",
            mensaje: "Las horas efectivas del horario deben ser mayores que cero.".into(),
        });
    }
    let tipo = deducir_tipo_jornada(entrada, salida);
    let maximo = maximo_diario_legal(tipo);
    if efectivas > maximo {
        return Err(ErrorApi::Validacion {
            codigo: "horario_excede_maximo_legal",
            mensaje: format!(
                "El horario tiene {efectivas} h efectivas y excede el máximo legal de {maximo} h para jornada {}.",
                tipo.nombre()
            ),
        });
    }
    Ok(tipo)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::str::FromStr;

    fn hora(texto: &str) -> NaiveTime {
        NaiveTime::parse_from_str(texto, "%H:%M").unwrap()
    }

    fn d(texto: &str) -> Decimal {
        Decimal::from_str(texto).unwrap()
    }

    fn codigo_de_error(error: ErrorApi) -> &'static str {
        match error {
            ErrorApi::Validacion { codigo, .. } => codigo,
            otro => panic!("se esperaba un error de validación y llegó {otro:?}"),
        }
    }

    #[test]
    fn codigo_de_cada_tipo_de_jornada() {
        assert_eq!(TipoJornada::Diurna.codigo(), "diurna");
        assert_eq!(TipoJornada::MixtaIniciadaDeDia.codigo(), "mixta_iniciada_de_dia");
        assert_eq!(TipoJornada::MixtaIniciadaDeNoche.codigo(), "mixta_iniciada_de_noche");
        assert_eq!(TipoJornada::Nocturna.codigo(), "nocturna");
    }

    #[test]
    fn periodo_diurno_va_de_6_a_18() {
        assert_eq!(periodo_de_hora(hora("06:00")), Periodo::Diurno);
        assert_eq!(periodo_de_hora(hora("17:59")), Periodo::Diurno);
        assert_eq!(periodo_de_hora(hora("18:00")), Periodo::Nocturno);
        assert_eq!(periodo_de_hora(hora("05:30")), Periodo::Nocturno);
        assert_eq!(periodo_de_hora(hora("00:00")), Periodo::Nocturno);
    }

    #[test]
    fn de_8_a_17_es_diurna() {
        assert_eq!(deducir_tipo_jornada(hora("08:00"), hora("17:00")), TipoJornada::Diurna);
    }

    #[test]
    fn de_6_a_18_es_diurna_porque_no_toca_el_periodo_nocturno() {
        assert_eq!(deducir_tipo_jornada(hora("06:00"), hora("18:00")), TipoJornada::Diurna);
    }

    #[test]
    fn de_15_a_21_tiene_3_horas_nocturnas_y_es_mixta_iniciada_de_dia() {
        assert_eq!(deducir_tipo_jornada(hora("15:00"), hora("21:00")), TipoJornada::MixtaIniciadaDeDia);
    }

    #[test]
    fn de_4_a_12_tiene_2_horas_nocturnas_y_es_mixta_iniciada_de_noche() {
        assert_eq!(deducir_tipo_jornada(hora("04:00"), hora("12:00")), TipoJornada::MixtaIniciadaDeNoche);
    }

    #[test]
    fn de_14_a_21_30_tiene_3_5_horas_nocturnas_y_es_nocturna() {
        assert_eq!(deducir_tipo_jornada(hora("14:00"), hora("21:30")), TipoJornada::Nocturna);
    }

    #[test]
    fn de_22_a_5_cruza_medianoche_y_es_nocturna() {
        assert_eq!(deducir_tipo_jornada(hora("22:00"), hora("05:00")), TipoJornada::Nocturna);
    }

    #[test]
    fn de_16_a_1_cruza_medianoche_con_7_horas_nocturnas_y_es_nocturna() {
        assert_eq!(deducir_tipo_jornada(hora("16:00"), hora("01:00")), TipoJornada::Nocturna);
    }

    #[test]
    fn horas_efectivas_restan_el_almuerzo_y_admiten_cruce_de_medianoche() {
        assert_eq!(horas_efectivas(hora("08:00"), hora("17:00"), 60), d("8"));
        assert_eq!(horas_efectivas(hora("12:00"), hora("20:00"), 30), d("7.5"));
        assert_eq!(horas_efectivas(hora("22:00"), hora("05:00"), 0), d("7"));
    }

    #[test]
    fn horas_para_planilla_son_8_7_5_y_7() {
        assert_eq!(horas_de_jornada_para_planilla(TipoJornada::Diurna), d("8"));
        assert_eq!(horas_de_jornada_para_planilla(TipoJornada::MixtaIniciadaDeDia), d("7.5"));
        assert_eq!(horas_de_jornada_para_planilla(TipoJornada::MixtaIniciadaDeNoche), d("7.5"));
        assert_eq!(horas_de_jornada_para_planilla(TipoJornada::Nocturna), d("7"));
    }

    #[test]
    fn horario_de_8_a_17_con_una_hora_de_almuerzo_es_valido_y_diurno() {
        assert_eq!(validar_horario(hora("08:00"), hora("17:00"), 60).unwrap(), TipoJornada::Diurna);
    }

    #[test]
    fn horario_de_7_a_17_con_una_hora_de_almuerzo_excede_el_maximo_diurno() {
        let error = validar_horario(hora("07:00"), hora("17:00"), 60).unwrap_err();
        assert_eq!(codigo_de_error(error), "horario_excede_maximo_legal");
    }

    #[test]
    fn horario_mixto_de_7_5_horas_es_valido() {
        assert_eq!(validar_horario(hora("12:00"), hora("20:00"), 30).unwrap(), TipoJornada::MixtaIniciadaDeDia);
    }

    #[test]
    fn horario_nocturno_de_8_horas_excede_el_maximo_de_7() {
        let error = validar_horario(hora("22:00"), hora("06:00"), 0).unwrap_err();
        assert_eq!(codigo_de_error(error), "horario_excede_maximo_legal");
    }

    #[test]
    fn horario_sin_horas_efectivas_es_invalido() {
        let error = validar_horario(hora("08:00"), hora("09:00"), 60).unwrap_err();
        assert_eq!(codigo_de_error(error), "horario_invalido");
    }
}
