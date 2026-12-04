//! Cálculo de horas extra: valida el registro, lo parte en tramos (medianoche, 06:00, 18:00 y topes del
//! art. 36) y aplica a cada tramo su recargo. Lógica pura; los factores llegan inyectados con el patrón
//! Estrategia (`ConfiguracionRecargos`).

use std::collections::{HashMap, HashSet};

use chrono::{Datelike, NaiveDate, NaiveDateTime, NaiveTime, TimeDelta, Timelike, Weekday};
use rust_decimal::{Decimal, RoundingStrategy};
use serde::{Serialize, Serializer};

use super::jornada::{periodo_de_hora, Periodo, TipoJornada, HORA_INICIO_PERIODO_DIURNO, HORA_INICIO_PERIODO_NOCTURNO};
use super::recargos::ConfiguracionRecargos;
use crate::solicitudes::reglas::{horario_en, HorarioVigencia};
use crate::error::ErrorApi;

/// Duración máxima de un solo registro de horas extra.
const DURACION_MAXIMA_HORAS: i64 = 24;

/// Tipo de día para el recargo: laborable, descanso o domingo, o feriado.
#[derive(Serialize, Debug, Clone, Copy, PartialEq, Eq)]
pub enum TipoDia {
    Laborable,
    DescansoODomingo,
    Feriado,
}

/// Horarios (con su vigencia) y feriados del departamento, para saber qué horario y qué tipo de día es cada fecha.
#[derive(Debug, Clone, Default)]
pub struct CalendarioDepartamento {
    pub horarios: Vec<HorarioVigencia>,
    pub feriados: HashSet<NaiveDate>,
}

impl CalendarioDepartamento {
    /// Horario que rige en `fecha` (el de `vigente_desde` más reciente que no pase de ella).
    pub fn horario_de(&self, fecha: NaiveDate) -> Option<&HorarioVigencia> {
        horario_en(&self.horarios, fecha)
    }

    /// Tipo de día de una fecha según el horario de ESA fecha: el feriado manda; domingo o día no laborable es descanso.
    pub fn tipo_de_dia(&self, fecha: NaiveDate) -> TipoDia {
        if self.feriados.contains(&fecha) {
            TipoDia::Feriado
        } else if fecha.weekday() == Weekday::Sun
            || !self.horario_de(fecha).is_some_and(|horario| horario.dias_laborables.contains(&fecha.weekday()))
        {
            TipoDia::DescansoODomingo
        } else {
            TipoDia::Laborable
        }
    }
}

/// Horas extra ya registradas de la persona, para aplicar los topes del art. 36.
#[derive(Debug, Clone, Default)]
pub struct AcumuladoPrevio {
    /// Horas extra por fecha.
    pub por_dia: HashMap<NaiveDate, Decimal>,
    /// Horas extra por semana; la clave es el lunes de la semana (lunes a domingo).
    pub por_semana: HashMap<NaiveDate, Decimal>,
}

/// Un pedazo del registro con un solo período, tipo de día y situación de tope.
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Tramo {
    #[serde(serialize_with = "serializar_fecha")]
    pub fecha: NaiveDate,
    #[serde(serialize_with = "serializar_momento")]
    pub inicio: NaiveDateTime,
    #[serde(serialize_with = "serializar_momento")]
    pub fin: NaiveDateTime,
    pub horas: Decimal,
    pub periodo: Periodo,
    pub tipo_dia: TipoDia,
    pub factor_art33: Decimal,
    pub recargo_dia: Decimal,
    pub excede_tope: bool,
    pub factor_total: Decimal,
    pub monto: Decimal,
}

/// Resultado del cálculo: los tramos, los totales y las advertencias para supervisor y RRHH.
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct DesgloseHorasExtra {
    pub tramos: Vec<Tramo>,
    pub total_horas: Decimal,
    pub total_monto: Decimal,
    pub advertencias: Vec<String>,
}

/// Escribe una fecha como `AAAA-MM-DD` (chrono no tiene activada la función `serde`).
fn serializar_fecha<S: Serializer>(fecha: &NaiveDate, serializador: S) -> Result<S::Ok, S::Error> {
    serializador.collect_str(&fecha.format("%Y-%m-%d"))
}

/// Escribe una fecha y hora como `AAAA-MM-DDTHH:MM:SS`.
fn serializar_momento<S: Serializer>(momento: &NaiveDateTime, serializador: S) -> Result<S::Ok, S::Error> {
    serializador.collect_str(&momento.format("%Y-%m-%dT%H:%M:%S"))
}

/// Lunes de la semana (lunes a domingo) a la que pertenece la fecha.
pub fn lunes_de_la_semana(fecha: NaiveDate) -> NaiveDate {
    fecha - TimeDelta::days(i64::from(fecha.weekday().num_days_from_monday()))
}

/// Redondea un monto a 2 decimales, mitad hacia arriba (0.125 → 0.13).
pub fn redondear_a_centavos(monto: Decimal) -> Decimal {
    let mut redondeado = monto.round_dp_with_strategy(2, RoundingStrategy::MidpointAwayFromZero);
    redondeado.rescale(2);
    redondeado
}

/// Error de validación con su código y mensaje.
fn error_de_validacion(codigo: &'static str, mensaje: String) -> ErrorApi {
    ErrorApi::Validacion { codigo, mensaje }
}

/// Fecha en formato DD/MM/AAAA para los mensajes.
fn fecha_legible(fecha: NaiveDate) -> String {
    fecha.format("%d/%m/%Y").to_string()
}

/// Verifica que el registro tenga fin posterior al inicio, bloques de 30 min y dure como mucho 24 h.
pub fn validar_bloques(inicio: NaiveDateTime, fin: NaiveDateTime) -> Result<(), ErrorApi> {
    if fin <= inicio {
        return Err(error_de_validacion(
            "horas_extra_rango_invalido",
            "La hora de fin debe ser posterior a la hora de inicio.".into(),
        ));
    }
    let es_bloque_de_30 = |momento: NaiveDateTime| {
        momento.second() == 0 && momento.nanosecond() == 0 && (momento.minute() == 0 || momento.minute() == 30)
    };
    if !es_bloque_de_30(inicio) || !es_bloque_de_30(fin) {
        return Err(error_de_validacion(
            "horas_extra_bloques_30_min",
            "Las horas extra deben registrarse en bloques exactos de 30 minutos (:00 o :30).".into(),
        ));
    }
    if fin - inicio > TimeDelta::hours(DURACION_MAXIMA_HORAS) {
        return Err(error_de_validacion(
            "horas_extra_rango_invalido",
            format!("Un registro de horas extra no puede durar más de {DURACION_MAXIMA_HORAS} horas."),
        ));
    }
    Ok(())
}

/// Verifica que, en días laborables, el registro no se solape con el turno que el horario de CADA fecha define
/// (incluido el día anterior al inicio, cuyo turno puede cruzar la medianoche).
pub fn validar_fuera_de_horario(
    inicio: NaiveDateTime,
    fin: NaiveDateTime,
    calendario: &CalendarioDepartamento,
) -> Result<(), ErrorApi> {
    let mut dia = inicio.date() - TimeDelta::days(1);
    while dia <= fin.date() {
        if let (TipoDia::Laborable, Some(horario)) = (calendario.tipo_de_dia(dia), calendario.horario_de(dia)) {
            let (entrada, salida) = (horario.entrada, horario.salida);
            let turno_inicio = dia.and_time(entrada);
            let turno_fin = if salida > entrada {
                dia.and_time(salida)
            } else {
                (dia + TimeDelta::days(1)).and_time(salida)
            };
            if inicio < turno_fin && turno_inicio < fin {
                return Err(error_de_validacion(
                    "horas_extra_dentro_del_horario",
                    format!("Las horas extra se solapan con el horario base del {}.", fecha_legible(dia)),
                ));
            }
        }
        dia += TimeDelta::days(1);
    }
    Ok(())
}

/// Siguiente corte de período después de `momento`: 06:00, 18:00 o la medianoche siguiente.
fn proximo_corte_de_periodo(momento: NaiveDateTime) -> NaiveDateTime {
    let medianoche = momento.date().and_time(NaiveTime::MIN);
    [
        medianoche + TimeDelta::hours(i64::from(HORA_INICIO_PERIODO_DIURNO)),
        medianoche + TimeDelta::hours(i64::from(HORA_INICIO_PERIODO_NOCTURNO)),
        medianoche + TimeDelta::days(1),
    ]
    .into_iter()
    .find(|corte| *corte > momento)
    .unwrap_or(medianoche + TimeDelta::days(1))
}

/// Horas (con decimales) entre dos momentos.
fn horas_entre(inicio: NaiveDateTime, fin: NaiveDateTime) -> Decimal {
    Decimal::from((fin - inicio).num_minutes()) / Decimal::from(60)
}

/// Minutos enteros (hacia abajo) que caben en una cantidad de horas.
fn minutos_enteros(horas: Decimal) -> i64 {
    let minutos = (horas * Decimal::from(60)).floor().normalize();
    i64::try_from(minutos.mantissa()).unwrap_or(i64::MAX)
}

/// Calcula el desglose por tramos y el monto de un registro de horas extra.
pub fn calcular_horas_extra(
    inicio: NaiveDateTime,
    fin: NaiveDateTime,
    tipo_jornada: TipoJornada,
    valor_hora: Decimal,
    calendario: &CalendarioDepartamento,
    acumulado: &AcumuladoPrevio,
    config: &ConfiguracionRecargos,
) -> Result<DesgloseHorasExtra, ErrorApi> {
    validar_bloques(inicio, fin)?;

    let mut acum_dia = acumulado.por_dia.clone();
    let mut acum_semana = acumulado.por_semana.clone();
    let mut tramos = Vec::new();
    let mut horas_excedidas = Decimal::ZERO;
    let mut cursor = inicio;

    while cursor < fin {
        let fecha = cursor.date();
        let lunes = lunes_de_la_semana(fecha);
        let fin_periodo = proximo_corte_de_periodo(cursor).min(fin);

        let usado_dia = acum_dia.get(&fecha).copied().unwrap_or(Decimal::ZERO);
        let usado_semana = acum_semana.get(&lunes).copied().unwrap_or(Decimal::ZERO);
        let restante = (config.tope_diario_horas - usado_dia)
            .max(Decimal::ZERO)
            .min((config.tope_semanal_horas - usado_semana).max(Decimal::ZERO));

        let (fin_tramo, excede_tope) = if restante.is_zero() {
            (fin_periodo, true)
        } else {
            let minutos_disponibles = minutos_enteros(restante);
            if minutos_disponibles <= 0 {
                (fin_periodo, true)
            } else {
                let corte_tope = cursor + TimeDelta::minutes(minutos_disponibles);
                (corte_tope.min(fin_periodo), false)
            }
        };

        // Con 10 decimales (los que guarda la base) lo pendiente y lo confirmado dan exactamente lo mismo.
        let horas = horas_entre(cursor, fin_tramo).round_dp(10).normalize();
        let periodo = periodo_de_hora(cursor.time());
        let tipo_dia = calendario.tipo_de_dia(fecha);
        let factor_art33 = config.factor_art33(tipo_jornada, periodo);
        let recargo_dia = config.recargo_del_dia(tipo_dia);
        let factor_tope = if excede_tope { config.factor_exceso_art36 } else { Decimal::ONE };
        let factor_total = (factor_art33 * (Decimal::ONE + recargo_dia) * factor_tope).normalize();
        let monto = redondear_a_centavos(horas * valor_hora * factor_total);

        tramos.push(Tramo {
            fecha,
            inicio: cursor,
            fin: fin_tramo,
            horas,
            periodo,
            tipo_dia,
            factor_art33,
            recargo_dia,
            excede_tope,
            factor_total,
            monto,
        });

        *acum_dia.entry(fecha).or_insert(Decimal::ZERO) += horas;
        *acum_semana.entry(lunes).or_insert(Decimal::ZERO) += horas;
        if excede_tope {
            horas_excedidas += horas;
        }
        cursor = fin_tramo;
    }

    let total_horas = tramos.iter().map(|t| t.horas).sum::<Decimal>().normalize();
    let total_monto = redondear_a_centavos(tramos.iter().map(|t| t.monto).sum());
    let mut advertencias = Vec::new();
    if horas_excedidas > Decimal::ZERO {
        advertencias.push(format!(
            "Se superó el tope legal del art. 36 ({} h diarias o {} h semanales): {} h llevan recargo adicional.",
            config.tope_diario_horas.normalize(),
            config.tope_semanal_horas.normalize(),
            horas_excedidas.normalize(),
        ));
    }

    Ok(DesgloseHorasExtra { tramos, total_horas, total_monto, advertencias })
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::str::FromStr;

    fn d(texto: &str) -> Decimal {
        Decimal::from_str(texto).unwrap()
    }

    fn fecha(texto: &str) -> NaiveDate {
        NaiveDate::parse_from_str(texto, "%Y-%m-%d").unwrap()
    }

    fn hora(texto: &str) -> NaiveTime {
        NaiveTime::parse_from_str(texto, "%H:%M").unwrap()
    }

    fn momento(dia: &str, hora_texto: &str) -> NaiveDateTime {
        fecha(dia).and_time(hora(hora_texto))
    }

    /// Lunes a viernes laborables; el martes 2026-12-08 es feriado.
    fn calendario_lunes_a_viernes() -> CalendarioDepartamento {
        calendario_con_horario("08:00", "17:00")
    }

    fn lunes_a_viernes() -> Vec<Weekday> {
        vec![Weekday::Mon, Weekday::Tue, Weekday::Wed, Weekday::Thu, Weekday::Fri]
    }

    /// Horario de entrada a salida desde siempre, de lunes a viernes; el martes 2026-12-08 es feriado.
    fn calendario_con_horario(entrada: &str, salida: &str) -> CalendarioDepartamento {
        CalendarioDepartamento {
            horarios: vec![horario_desde(NaiveDate::MIN, lunes_a_viernes(), entrada, salida)],
            feriados: HashSet::from([fecha("2026-12-08")]),
        }
    }

    fn horario_desde(desde: NaiveDate, dias: Vec<Weekday>, entrada: &str, salida: &str) -> HorarioVigencia {
        HorarioVigencia { vigente_desde: desde, dias_laborables: dias, entrada: hora(entrada), salida: hora(salida) }
    }

    fn codigo_de_error(error: ErrorApi) -> &'static str {
        match error {
            ErrorApi::Validacion { codigo, .. } => codigo,
            otro => panic!("se esperaba un error de validación y llegó {otro:?}"),
        }
    }

    fn calcular_diurna(inicio: NaiveDateTime, fin: NaiveDateTime, acumulado: &AcumuladoPrevio) -> DesgloseHorasExtra {
        calcular_horas_extra(
            inicio,
            fin,
            TipoJornada::Diurna,
            d("10.00"),
            &calendario_lunes_a_viernes(),
            acumulado,
            &ConfiguracionRecargos::default(),
        )
        .unwrap()
    }

    // --- Calendario ---

    #[test]
    fn tipo_de_dia_feriado_manda_y_domingo_o_no_laborable_es_descanso() {
        let mut calendario = calendario_lunes_a_viernes();
        calendario.feriados.insert(fecha("2026-12-06"));
        assert_eq!(calendario.tipo_de_dia(fecha("2026-12-01")), TipoDia::Laborable); // martes
        assert_eq!(calendario.tipo_de_dia(fecha("2026-12-08")), TipoDia::Feriado); // martes feriado
        assert_eq!(calendario.tipo_de_dia(fecha("2026-12-05")), TipoDia::DescansoODomingo); // sábado
        assert_eq!(calendario.tipo_de_dia(fecha("2026-12-06")), TipoDia::Feriado); // domingo feriado
        assert_eq!(calendario.tipo_de_dia(fecha("2026-12-13")), TipoDia::DescansoODomingo); // domingo
    }

    #[test]
    fn domingo_es_descanso_aunque_figure_como_laborable() {
        let calendario = CalendarioDepartamento {
            horarios: vec![horario_desde(NaiveDate::MIN, vec![Weekday::Sun], "08:00", "17:00")],
            feriados: HashSet::new(),
        };
        assert_eq!(calendario.tipo_de_dia(fecha("2026-12-06")), TipoDia::DescansoODomingo);
    }

    #[test]
    fn lunes_de_la_semana_va_de_lunes_a_domingo() {
        assert_eq!(lunes_de_la_semana(fecha("2026-12-01")), fecha("2026-11-30"));
        assert_eq!(lunes_de_la_semana(fecha("2026-11-30")), fecha("2026-11-30"));
        assert_eq!(lunes_de_la_semana(fecha("2026-12-06")), fecha("2026-11-30"));
        assert_eq!(lunes_de_la_semana(fecha("2026-12-07")), fecha("2026-12-07"));
    }

    #[test]
    fn redondeo_a_centavos_es_mitad_hacia_arriba() {
        assert_eq!(redondear_a_centavos(d("0.125")), d("0.13"));
        assert_eq!(redondear_a_centavos(d("2.675")), d("2.68"));
        assert_eq!(redondear_a_centavos(d("10.9375")), d("10.94"));
        assert_eq!(redondear_a_centavos(d("12.5")).to_string(), "12.50");
    }

    // --- Validación de bloques ---

    #[test]
    fn bloques_validos_en_hora_y_media_hora() {
        assert!(validar_bloques(momento("2026-12-01", "17:30"), momento("2026-12-01", "19:00")).is_ok());
    }

    #[test]
    fn inicio_a_las_17_15_no_es_bloque_de_30_minutos() {
        let error = validar_bloques(momento("2026-12-01", "17:15"), momento("2026-12-01", "18:00")).unwrap_err();
        assert_eq!(codigo_de_error(error), "horas_extra_bloques_30_min");
    }

    #[test]
    fn segundos_distintos_de_cero_no_son_bloque_de_30_minutos() {
        let inicio = momento("2026-12-01", "17:00") + TimeDelta::seconds(30);
        let error = validar_bloques(inicio, momento("2026-12-01", "18:00")).unwrap_err();
        assert_eq!(codigo_de_error(error), "horas_extra_bloques_30_min");
    }

    #[test]
    fn fin_igual_o_anterior_al_inicio_es_rango_invalido() {
        let igual = validar_bloques(momento("2026-12-01", "18:00"), momento("2026-12-01", "18:00")).unwrap_err();
        assert_eq!(codigo_de_error(igual), "horas_extra_rango_invalido");
        let antes = validar_bloques(momento("2026-12-01", "18:00"), momento("2026-12-01", "17:00")).unwrap_err();
        assert_eq!(codigo_de_error(antes), "horas_extra_rango_invalido");
    }

    #[test]
    fn mas_de_24_horas_es_rango_invalido() {
        assert!(validar_bloques(momento("2026-12-01", "17:00"), momento("2026-12-02", "17:00")).is_ok());
        let error = validar_bloques(momento("2026-12-01", "17:00"), momento("2026-12-02", "17:30")).unwrap_err();
        assert_eq!(codigo_de_error(error), "horas_extra_rango_invalido");
    }

    // --- Fuera del horario ---

    #[test]
    fn martes_de_16_a_18_se_solapa_con_el_horario_de_8_a_17() {
        let error = validar_fuera_de_horario(
            momento("2026-12-01", "16:00"),
            momento("2026-12-01", "18:00"),
            &calendario_con_horario("08:00", "17:00"),
        )
        .unwrap_err();
        assert_eq!(codigo_de_error(error), "horas_extra_dentro_del_horario");
    }

    #[test]
    fn martes_desde_la_hora_de_salida_esta_fuera_del_horario() {
        let resultado = validar_fuera_de_horario(
            momento("2026-12-01", "17:00"),
            momento("2026-12-01", "19:00"),
            &calendario_con_horario("08:00", "17:00"),
        );
        assert!(resultado.is_ok());
    }

    #[test]
    fn sabado_no_laborable_se_permite_cualquier_hora() {
        let resultado = validar_fuera_de_horario(
            momento("2026-12-05", "09:00"),
            momento("2026-12-05", "11:00"),
            &calendario_con_horario("08:00", "17:00"),
        );
        assert!(resultado.is_ok());
    }

    #[test]
    fn feriado_entre_semana_se_permite_dentro_del_horario() {
        let resultado = validar_fuera_de_horario(
            momento("2026-12-08", "10:00"),
            momento("2026-12-08", "12:00"),
            &calendario_con_horario("08:00", "17:00"),
        );
        assert!(resultado.is_ok());
    }

    #[test]
    fn turno_nocturno_del_viernes_que_termina_el_sabado_bloquea_esas_horas() {
        // Turno 22:00–06:00 de lunes a viernes: el del viernes 04/12 termina el sábado 05/12 a las 06:00.
        let error = validar_fuera_de_horario(
            momento("2026-12-05", "05:00"),
            momento("2026-12-05", "07:00"),
            &calendario_con_horario("22:00", "06:00"),
        )
        .unwrap_err();
        assert_eq!(codigo_de_error(error), "horas_extra_dentro_del_horario");
    }

    #[test]
    fn cambio_de_horario_al_dia_siguiente_se_respeta() {
        // Martes 2026-12-01 (D): lun-vie 08-17 hasta D y 06-14 desde D+1.
        let calendario = CalendarioDepartamento {
            horarios: vec![
                horario_desde(NaiveDate::MIN, lunes_a_viernes(), "08:00", "17:00"),
                horario_desde(fecha("2026-12-02"), lunes_a_viernes(), "06:00", "14:00"),
            ],
            feriados: HashSet::new(),
        };
        let error =
            validar_fuera_de_horario(momento("2026-12-01", "18:00"), momento("2026-12-02", "08:00"), &calendario).unwrap_err();
        assert_eq!(codigo_de_error(error), "horas_extra_dentro_del_horario");
    }

    #[test]
    fn turno_nocturno_anterior_al_cambio_bloquea() {
        // Turno 22-05 hasta D (martes 2026-12-01) y 08-17 desde D+1: el turno de D termina D+1 a las 05:00.
        let calendario = CalendarioDepartamento {
            horarios: vec![
                horario_desde(NaiveDate::MIN, lunes_a_viernes(), "22:00", "05:00"),
                horario_desde(fecha("2026-12-02"), lunes_a_viernes(), "08:00", "17:00"),
            ],
            feriados: HashSet::new(),
        };
        let error =
            validar_fuera_de_horario(momento("2026-12-02", "00:00"), momento("2026-12-02", "04:00"), &calendario).unwrap_err();
        assert_eq!(codigo_de_error(error), "horas_extra_dentro_del_horario");
    }

    #[test]
    fn tipo_de_dia_del_segundo_tramo_usa_su_horario() {
        // Desde el miércoles 2026-12-02 el departamento ya no trabaja los miércoles.
        let calendario = CalendarioDepartamento {
            horarios: vec![
                horario_desde(NaiveDate::MIN, lunes_a_viernes(), "08:00", "17:00"),
                horario_desde(
                    fecha("2026-12-02"),
                    vec![Weekday::Mon, Weekday::Tue, Weekday::Thu, Weekday::Fri],
                    "08:00",
                    "17:00",
                ),
            ],
            feriados: HashSet::new(),
        };
        let desglose = calcular_horas_extra(
            momento("2026-12-01", "22:00"),
            momento("2026-12-02", "02:00"),
            TipoJornada::Diurna,
            d("10.00"),
            &calendario,
            &AcumuladoPrevio::default(),
            &ConfiguracionRecargos::default(),
        )
        .unwrap();
        let tipos: Vec<TipoDia> = desglose.tramos.iter().map(|tramo| tramo.tipo_dia).collect();
        assert_eq!(tipos, vec![TipoDia::Laborable, TipoDia::DescansoODomingo]);
    }

    // --- Cálculo ---

    #[test]
    fn martes_de_17_a_20_jornada_diurna_suma_42_50() {
        let desglose =
            calcular_diurna(momento("2026-12-01", "17:00"), momento("2026-12-01", "20:00"), &AcumuladoPrevio::default());
        assert_eq!(desglose.tramos.len(), 2);
        let primero = &desglose.tramos[0];
        assert_eq!((primero.inicio, primero.fin), (momento("2026-12-01", "17:00"), momento("2026-12-01", "18:00")));
        assert_eq!(primero.periodo, Periodo::Diurno);
        assert_eq!(primero.tipo_dia, TipoDia::Laborable);
        assert_eq!(primero.factor_art33, d("1.25"));
        assert_eq!(primero.factor_total, d("1.25"));
        assert_eq!(primero.monto, d("12.50"));
        let segundo = &desglose.tramos[1];
        assert_eq!(segundo.periodo, Periodo::Nocturno);
        assert_eq!(segundo.horas, d("2"));
        assert_eq!(segundo.factor_total, d("1.50"));
        assert_eq!(segundo.monto, d("30.00"));
        assert_eq!(desglose.total_horas, d("3"));
        assert_eq!(desglose.total_monto, d("42.50"));
        assert!(desglose.advertencias.is_empty());
        assert!(desglose.tramos.iter().all(|tramo| !tramo.excede_tope));
    }

    #[test]
    fn cruce_de_medianoche_hacia_feriado_aplica_el_recargo_solo_despues_de_las_00() {
        // Lunes 07/12 laborable 22:00 → martes 08/12 feriado 02:00.
        let desglose =
            calcular_diurna(momento("2026-12-07", "22:00"), momento("2026-12-08", "02:00"), &AcumuladoPrevio::default());
        assert_eq!(desglose.tramos.len(), 2);
        let antes = &desglose.tramos[0];
        assert_eq!(antes.fecha, fecha("2026-12-07"));
        assert_eq!(antes.tipo_dia, TipoDia::Laborable);
        assert_eq!(antes.monto, d("30.00")); // 2 h × 10 × 1.50
        let despues = &desglose.tramos[1];
        assert_eq!(despues.fecha, fecha("2026-12-08"));
        assert_eq!(despues.tipo_dia, TipoDia::Feriado);
        assert_eq!(despues.recargo_dia, d("1.50"));
        assert_eq!(despues.factor_total, d("3.75")); // 1.50 × 2.50
        assert_eq!(despues.monto, d("75.00"));
        assert_eq!(desglose.total_monto, d("105.00"));
        assert!(desglose.advertencias.is_empty());
    }

    #[test]
    fn domingo_de_8_a_10_lleva_50_por_ciento_adicional() {
        let desglose =
            calcular_diurna(momento("2026-12-06", "08:00"), momento("2026-12-06", "10:00"), &AcumuladoPrevio::default());
        assert_eq!(desglose.tramos.len(), 1);
        assert_eq!(desglose.tramos[0].tipo_dia, TipoDia::DescansoODomingo);
        assert_eq!(desglose.tramos[0].factor_total, d("1.875")); // 1.25 × 1.50
        assert_eq!(desglose.total_monto, d("37.50"));
    }

    #[test]
    fn jornada_mixta_iniciada_de_noche_paga_75_por_ciento_de_dia() {
        let desglose = calcular_horas_extra(
            momento("2026-12-01", "12:00"),
            momento("2026-12-01", "13:00"),
            TipoJornada::MixtaIniciadaDeNoche,
            d("10.00"),
            &calendario_lunes_a_viernes(),
            &AcumuladoPrevio::default(),
            &ConfiguracionRecargos::default(),
        )
        .unwrap();
        assert_eq!(desglose.total_monto, d("17.50"));
    }

    #[test]
    fn tope_diario_del_art_36_parte_el_tramo_y_advierte() {
        let acumulado = AcumuladoPrevio {
            por_dia: HashMap::from([(fecha("2026-12-01"), d("2"))]),
            por_semana: HashMap::from([(fecha("2026-11-30"), d("2"))]),
        };
        let desglose = calcular_diurna(momento("2026-12-01", "17:00"), momento("2026-12-01", "19:00"), &acumulado);
        assert_eq!(desglose.tramos.len(), 2);
        assert!(!desglose.tramos[0].excede_tope);
        assert_eq!(desglose.tramos[0].monto, d("12.50"));
        assert!(desglose.tramos[1].excede_tope);
        assert_eq!(desglose.tramos[1].factor_total, d("2.625")); // 1.50 × 1.75
        assert_eq!(desglose.tramos[1].monto, d("26.25"));
        assert_eq!(desglose.total_monto, d("38.75"));
        assert_eq!(desglose.advertencias.len(), 1);
        assert!(desglose.advertencias[0].contains("art. 36"));
        assert!(desglose.advertencias[0].contains(": 1 h"));
    }

    #[test]
    fn tope_semanal_del_art_36_parte_en_la_media_hora_exacta() {
        let acumulado = AcumuladoPrevio {
            por_dia: HashMap::new(),
            por_semana: HashMap::from([(fecha("2026-11-30"), d("8.5"))]),
        };
        let desglose = calcular_diurna(momento("2026-12-01", "17:00"), momento("2026-12-01", "18:00"), &acumulado);
        assert_eq!(desglose.tramos.len(), 2);
        let normal = &desglose.tramos[0];
        assert_eq!((normal.inicio, normal.fin), (momento("2026-12-01", "17:00"), momento("2026-12-01", "17:30")));
        assert!(!normal.excede_tope);
        assert_eq!(normal.monto, d("6.25")); // 0.5 × 10 × 1.25
        let excedido = &desglose.tramos[1];
        assert_eq!((excedido.inicio, excedido.fin), (momento("2026-12-01", "17:30"), momento("2026-12-01", "18:00")));
        assert!(excedido.excede_tope);
        assert_eq!(excedido.monto, d("10.94")); // 0.5 × 10 × 1.25 × 1.75 = 10.9375
        assert_eq!(desglose.total_monto, d("17.19"));
        assert_eq!(desglose.total_horas, d("1"));
        assert!(desglose.advertencias[0].contains(": 0.5 h"));
    }

    #[test]
    fn la_semana_nueva_empieza_el_lunes_a_las_00() {
        // Domingo 06/12 23:00 → lunes 07/12 01:00, con la semana del 30/11 ya en 9 h.
        let acumulado = AcumuladoPrevio {
            por_dia: HashMap::new(),
            por_semana: HashMap::from([(fecha("2026-11-30"), d("9"))]),
        };
        let desglose = calcular_diurna(momento("2026-12-06", "23:00"), momento("2026-12-07", "01:00"), &acumulado);
        assert_eq!(desglose.tramos.len(), 2);
        assert!(desglose.tramos[0].excede_tope);
        assert_eq!(desglose.tramos[0].monto, d("39.38")); // 1 × 10 × 1.50 × 1.50 × 1.75 = 39.375
        assert!(!desglose.tramos[1].excede_tope);
        assert_eq!(desglose.tramos[1].tipo_dia, TipoDia::Laborable);
        assert_eq!(desglose.tramos[1].monto, d("15.00")); // 1 × 10 × 1.50
        assert_eq!(desglose.total_monto, d("54.38"));
    }

    #[test]
    fn el_registro_cuenta_para_el_tope_de_su_propio_dia() {
        // 4 h de 14:00 a 18:00 un sábado: las 3 primeras normales y la cuarta excede el tope diario.
        let desglose =
            calcular_diurna(momento("2026-12-05", "14:00"), momento("2026-12-05", "18:00"), &AcumuladoPrevio::default());
        assert_eq!(desglose.tramos.len(), 2);
        assert_eq!(desglose.tramos[0].horas, d("3"));
        assert_eq!(desglose.tramos[0].monto, d("56.25")); // 3 × 10 × 1.25 × 1.50
        assert_eq!(desglose.tramos[1].horas, d("1"));
        assert!(desglose.tramos[1].excede_tope);
        assert_eq!(desglose.tramos[1].monto, d("32.81")); // 1 × 10 × 1.25 × 1.50 × 1.75 = 32.8125
        assert_eq!(desglose.total_monto, d("89.06"));
    }

    #[test]
    fn un_cambio_en_la_configuracion_cambia_el_resultado() {
        let config = ConfiguracionRecargos { diurna_periodo_diurno: d("1.30"), ..Default::default() };
        let desglose = calcular_horas_extra(
            momento("2026-12-01", "17:00"),
            momento("2026-12-01", "18:00"),
            TipoJornada::Diurna,
            d("10.00"),
            &calendario_lunes_a_viernes(),
            &AcumuladoPrevio::default(),
            &config,
        )
        .unwrap();
        assert_eq!(desglose.total_monto, d("13.00"));
    }

    #[test]
    fn calcular_rechaza_bloques_invalidos() {
        let error = calcular_horas_extra(
            momento("2026-12-01", "17:15"),
            momento("2026-12-01", "18:00"),
            TipoJornada::Diurna,
            d("10.00"),
            &calendario_lunes_a_viernes(),
            &AcumuladoPrevio::default(),
            &ConfiguracionRecargos::default(),
        )
        .unwrap_err();
        assert_eq!(codigo_de_error(error), "horas_extra_bloques_30_min");
    }

    #[test]
    fn el_desglose_se_serializa_con_fechas_legibles() {
        let desglose =
            calcular_diurna(momento("2026-12-01", "17:00"), momento("2026-12-01", "18:00"), &AcumuladoPrevio::default());
        let json = serde_json::to_value(&desglose).unwrap();
        assert_eq!(json["tramos"][0]["fecha"], "2026-12-01");
        assert_eq!(json["tramos"][0]["inicio"], "2026-12-01T17:00:00");
        assert_eq!(json["tramos"][0]["periodo"], "Diurno");
    }
}
