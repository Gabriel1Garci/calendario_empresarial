//! Patrón Reglas puras + máquina de estados (sin base de datos ni HTTP): estados y transiciones de un registro de
//! horas extra, plazo, solape, valor de la hora y los códigos de texto que se guardan y se envían al cliente.

use std::collections::HashMap;

use chrono::{Duration, NaiveDate, NaiveDateTime};
use rust_decimal::Decimal;
use serde::Serialize;

use super::calculo::{lunes_de_la_semana, AcumuladoPrevio, TipoDia, Tramo};
use super::jornada::{horas_de_jornada_para_planilla, Periodo, TipoJornada};
use crate::error::ErrorApi;
use crate::planilla::calculo::valor_hora as valor_hora_de_planilla;
use crate::planilla::configuracion::ConfiguracionPlanilla;
use crate::roles::Rol;

/// Días hacia atrás que se admiten para registrar horas extra.
const MAXIMO_DIAS_ATRAS: i64 = 60;

/// Estado de un registro de horas extra.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EstadoHorasExtra {
    PendienteSupervisor,
    PendienteRrhh,
    Confirmada,
    Rechazada,
}

impl EstadoHorasExtra {
    /// Texto que se guarda en la columna `estado` y se envía al cliente.
    pub fn codigo(self) -> &'static str {
        match self {
            EstadoHorasExtra::PendienteSupervisor => "pendiente_supervisor",
            EstadoHorasExtra::PendienteRrhh => "pendiente_rrhh",
            EstadoHorasExtra::Confirmada => "confirmada",
            EstadoHorasExtra::Rechazada => "rechazada",
        }
    }

    /// Estado en palabras, para los mensajes de error.
    fn legible(self) -> &'static str {
        match self {
            EstadoHorasExtra::PendienteSupervisor => "pendiente del supervisor",
            EstadoHorasExtra::PendienteRrhh => "pendiente de RRHH",
            EstadoHorasExtra::Confirmada => "confirmada",
            EstadoHorasExtra::Rechazada => "rechazada",
        }
    }

    /// Si todavía espera una decisión.
    pub fn esta_pendiente(self) -> bool {
        matches!(self, EstadoHorasExtra::PendienteSupervisor | EstadoHorasExtra::PendienteRrhh)
    }
}

impl TryFrom<String> for EstadoHorasExtra {
    type Error = String;

    /// Convierte el texto de la columna `estado` (sqlx lee el ENUM de MariaDB como texto).
    fn try_from(texto: String) -> Result<Self, Self::Error> {
        match texto.as_str() {
            "pendiente_supervisor" => Ok(EstadoHorasExtra::PendienteSupervisor),
            "pendiente_rrhh" => Ok(EstadoHorasExtra::PendienteRrhh),
            "confirmada" => Ok(EstadoHorasExtra::Confirmada),
            "rechazada" => Ok(EstadoHorasExtra::Rechazada),
            otro => Err(format!("estado de horas extra desconocido: {otro}")),
        }
    }
}

/// Lo que se hace con un registro. `departamento_sin_supervisor` significa que nadie más puede decidir el primer
/// nivel: el departamento no tiene supervisor o el supervisor es la propia persona.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccionHorasExtra {
    AprobarSupervisor,
    Confirmar { departamento_sin_supervisor: bool },
    Rechazar { por_rrhh: bool, departamento_sin_supervisor: bool },
}

/// Estado que resulta de aplicar `accion` a un registro en `actual`; si no se permite, 409 `transicion_invalida`.
pub fn siguiente_estado(actual: EstadoHorasExtra, accion: AccionHorasExtra) -> Result<EstadoHorasExtra, ErrorApi> {
    use AccionHorasExtra as A;
    use EstadoHorasExtra as E;
    let resultado = match (actual, accion) {
        (E::PendienteSupervisor, A::AprobarSupervisor) => Some(E::PendienteRrhh),
        (E::PendienteRrhh, A::Confirmar { .. }) => Some(E::Confirmada),
        // Sin otro supervisor que decida, RRHH confirma directamente el registro que quedó huérfano.
        (E::PendienteSupervisor, A::Confirmar { departamento_sin_supervisor: true }) => Some(E::Confirmada),
        // En "pendiente del supervisor" rechaza el supervisor, o RRHH si nadie más puede decidir ese nivel.
        (E::PendienteSupervisor, A::Rechazar { por_rrhh, departamento_sin_supervisor })
            if !por_rrhh || departamento_sin_supervisor =>
        {
            Some(E::Rechazada)
        }
        (E::PendienteRrhh, A::Rechazar { por_rrhh: true, .. }) => Some(E::Rechazada),
        _ => None,
    };
    resultado.ok_or_else(|| ErrorApi::Conflicto {
        codigo: "transicion_invalida",
        mensaje: format!("El registro está {} y no admite esta acción.", actual.legible()),
    })
}

/// Estado con el que nace un registro: va directo a RRHH si lo registra un supervisor o si nadie más puede
/// decidir el primer nivel.
pub fn estado_inicial(rol: Rol, departamento_sin_supervisor: bool) -> EstadoHorasExtra {
    if rol == Rol::Supervisor || departamento_sin_supervisor {
        EstadoHorasExtra::PendienteRrhh
    } else {
        EstadoHorasExtra::PendienteSupervisor
    }
}

/// Si dos intervalos `(inicio, fin)` se solapan; tocarse en el borde no es solaparse.
pub fn se_solapan(a: (NaiveDateTime, NaiveDateTime), b: (NaiveDateTime, NaiveDateTime)) -> bool {
    a.0 < b.1 && b.0 < a.1
}

/// Días al mes con los que se calcula el valor de la hora: 26 con seis días laborables, 22 con cinco o menos
/// y 30 con siete.
pub fn dias_por_mes(dias_laborables: usize) -> Decimal {
    match dias_laborables {
        7.. => Decimal::from(30),
        6 => Decimal::from(26),
        _ => Decimal::from(22),
    }
}

/// Valor de la hora ordinaria: salario / días al mes / horas de la jornada, con la fórmula de la planilla.
pub fn valor_hora(salario: Decimal, dias_laborables: usize, jornada: TipoJornada) -> Decimal {
    let configuracion = ConfiguracionPlanilla { dias_por_mes: dias_por_mes(dias_laborables), ..Default::default() };
    valor_hora_de_planilla(salario, horas_de_jornada_para_planilla(jornada), &configuracion)
}

/// Valida el plazo de un registro: el fin no puede pasar de `ahora`, el inicio no puede ser de hace más de
/// 60 días ni anterior al ingreso de la persona.
pub fn validar_plazo(
    inicio: NaiveDateTime,
    fin: NaiveDateTime,
    ahora: NaiveDateTime,
    ingreso: Option<NaiveDate>,
) -> Result<(), ErrorApi> {
    let invalido = |codigo, mensaje: &str| ErrorApi::Validacion { codigo, mensaje: mensaje.into() };
    if fin > ahora {
        return Err(invalido("fecha_futura", "Solo se registran horas extra que ya ocurrieron."));
    }
    if inicio.date() < ahora.date() - Duration::days(MAXIMO_DIAS_ATRAS) {
        return Err(invalido("fecha_muy_antigua", "Solo se registran horas extra de los últimos 60 días."));
    }
    if ingreso.is_some_and(|ingreso| inicio.date() < ingreso) {
        return Err(invalido("antes_del_ingreso", "La fecha es anterior al ingreso de la persona."));
    }
    Ok(())
}

/// Del lunes de la semana del inicio al domingo de la semana del fin: el rango de horas confirmadas que cuenta.
pub fn rango_de_semanas(inicio: NaiveDateTime, fin: NaiveDateTime) -> (NaiveDate, NaiveDate) {
    // El último instante del registro es un segundo antes de `fin`: un fin a medianoche no abre otra semana.
    let ultimo = (fin - Duration::seconds(1)).date();
    (lunes_de_la_semana(inicio.date()), lunes_de_la_semana(ultimo) + Duration::days(6))
}

/// Horas confirmadas por fecha, ordenadas como lo pide el cálculo: por día y por semana (clave: lunes).
pub fn acumulado_previo(por_fecha: &HashMap<NaiveDate, Decimal>) -> AcumuladoPrevio {
    let mut acumulado = AcumuladoPrevio { por_dia: por_fecha.clone(), por_semana: HashMap::new() };
    for (fecha, horas) in por_fecha {
        *acumulado.por_semana.entry(lunes_de_la_semana(*fecha)).or_insert(Decimal::ZERO) += *horas;
    }
    acumulado
}

/// Código de texto del período en la base y en la API.
pub fn codigo_de_periodo(periodo: Periodo) -> &'static str {
    match periodo {
        Periodo::Diurno => "diurno",
        Periodo::Nocturno => "nocturno",
    }
}

/// Período desde su código de texto.
pub fn periodo_desde_codigo(codigo: &str) -> Option<Periodo> {
    match codigo {
        "diurno" => Some(Periodo::Diurno),
        "nocturno" => Some(Periodo::Nocturno),
        _ => None,
    }
}

/// Código de texto del tipo de día en la base y en la API.
pub fn codigo_de_tipo_dia(tipo: TipoDia) -> &'static str {
    match tipo {
        TipoDia::Laborable => "laborable",
        TipoDia::DescansoODomingo => "descanso",
        TipoDia::Feriado => "feriado",
    }
}

/// Tipo de día desde su código de texto.
pub fn tipo_de_dia_desde_codigo(codigo: &str) -> Option<TipoDia> {
    match codigo {
        "laborable" => Some(TipoDia::Laborable),
        "descanso" => Some(TipoDia::DescansoODomingo),
        "feriado" => Some(TipoDia::Feriado),
        _ => None,
    }
}

/// Advertencias del desglose, iguales para un registro pendiente y para uno confirmado (salen solo de los tramos).
pub fn advertencias_de(tramos: &[Tramo]) -> Vec<String> {
    let excedidas: Decimal = tramos.iter().filter(|tramo| tramo.excede_tope).map(|tramo| tramo.horas).sum();
    if excedidas.is_zero() {
        return Vec::new();
    }
    vec![format!("Se superó el tope legal del art. 36: {} h llevan recargo adicional.", excedidas.normalize())]
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::str::FromStr;

    fn d(texto: &str) -> Decimal {
        Decimal::from_str(texto).unwrap()
    }

    fn momento(texto: &str) -> NaiveDateTime {
        NaiveDateTime::parse_from_str(texto, "%Y-%m-%d %H:%M").unwrap()
    }

    fn fecha(texto: &str) -> NaiveDate {
        NaiveDate::parse_from_str(texto, "%Y-%m-%d").unwrap()
    }

    fn codigo_de(error: ErrorApi) -> &'static str {
        match error {
            ErrorApi::Conflicto { codigo, .. } | ErrorApi::Validacion { codigo, .. } => codigo,
            otro => panic!("error inesperado: {otro:?}"),
        }
    }

    #[test]
    fn flujo_y_transiciones_invalidas() {
        use AccionHorasExtra::*;
        use EstadoHorasExtra::*;
        let con_supervisor = Confirmar { departamento_sin_supervisor: false };
        let huerfano = Confirmar { departamento_sin_supervisor: true };
        let rechaza = |por_rrhh, departamento_sin_supervisor| Rechazar { por_rrhh, departamento_sin_supervisor };
        assert_eq!(siguiente_estado(PendienteSupervisor, AprobarSupervisor).unwrap(), PendienteRrhh);
        assert_eq!(siguiente_estado(PendienteRrhh, con_supervisor).unwrap(), Confirmada);
        assert_eq!(siguiente_estado(PendienteSupervisor, huerfano).unwrap(), Confirmada);
        assert_eq!(siguiente_estado(PendienteSupervisor, rechaza(false, false)).unwrap(), Rechazada);
        assert_eq!(siguiente_estado(PendienteSupervisor, rechaza(true, true)).unwrap(), Rechazada);
        assert_eq!(siguiente_estado(PendienteRrhh, rechaza(true, false)).unwrap(), Rechazada);
        // Tabla de lo que no se permite.
        let invalidas = [
            (PendienteSupervisor, con_supervisor),
            (PendienteSupervisor, rechaza(true, false)),
            (PendienteRrhh, AprobarSupervisor),
            (PendienteRrhh, rechaza(false, false)),
            (PendienteRrhh, rechaza(false, true)),
            (Confirmada, AprobarSupervisor),
            (Confirmada, con_supervisor),
            (Confirmada, huerfano),
            (Confirmada, rechaza(true, true)),
            (Rechazada, AprobarSupervisor),
            (Rechazada, huerfano),
            (Rechazada, rechaza(true, true)),
        ];
        for (estado, accion) in invalidas {
            let error = siguiente_estado(estado, accion).expect_err(&format!("{estado:?} con {accion:?}"));
            assert_eq!(codigo_de(error), "transicion_invalida", "{estado:?} con {accion:?}");
        }
    }

    #[test]
    fn estado_inicial_segun_quien_registra() {
        assert_eq!(estado_inicial(Rol::Colaborador, false), EstadoHorasExtra::PendienteSupervisor);
        assert_eq!(estado_inicial(Rol::Colaborador, true), EstadoHorasExtra::PendienteRrhh);
        assert_eq!(estado_inicial(Rol::Supervisor, false), EstadoHorasExtra::PendienteRrhh);
    }

    #[test]
    fn estados_van_y_vienen_como_texto() {
        for estado in [
            EstadoHorasExtra::PendienteSupervisor,
            EstadoHorasExtra::PendienteRrhh,
            EstadoHorasExtra::Confirmada,
            EstadoHorasExtra::Rechazada,
        ] {
            assert_eq!(EstadoHorasExtra::try_from(estado.codigo().to_string()), Ok(estado));
        }
        assert!(EstadoHorasExtra::try_from("otro".to_string()).is_err());
        assert!(EstadoHorasExtra::PendienteRrhh.esta_pendiente() && !EstadoHorasExtra::Confirmada.esta_pendiente());
    }

    #[test]
    fn solape_y_borde() {
        let a = (momento("2026-11-27 17:00"), momento("2026-11-27 19:00"));
        assert!(se_solapan(a, (momento("2026-11-27 18:00"), momento("2026-11-27 20:00"))));
        assert!(se_solapan(a, (momento("2026-11-27 17:30"), momento("2026-11-27 18:00"))));
        assert!(se_solapan(a, a));
        // Tocarse en el borde no es solaparse, en ninguno de los dos sentidos.
        assert!(!se_solapan(a, (momento("2026-11-27 19:00"), momento("2026-11-27 20:00"))));
        assert!(!se_solapan(a, (momento("2026-11-27 15:00"), momento("2026-11-27 17:00"))));
        assert!(!se_solapan(a, (momento("2026-11-28 17:00"), momento("2026-11-28 19:00"))));
    }

    #[test]
    fn valor_hora_de_cinco_y_seis_dias() {
        assert_eq!(valor_hora(d("880"), 5, TipoJornada::Diurna), d("5"));
        assert_eq!(valor_hora(d("1040"), 6, TipoJornada::Diurna), d("5"));
        assert_eq!(dias_por_mes(6), d("26"));
        assert_eq!(dias_por_mes(5), d("22"));
        // Jornada mixta: 7.5 horas.
        assert_eq!(valor_hora(d("1650"), 5, TipoJornada::MixtaIniciadaDeDia), d("10"));
    }

    #[test]
    fn plazo_del_registro() {
        let ahora = momento("2026-11-29 10:00");
        let bien = (momento("2026-11-27 17:00"), momento("2026-11-27 20:00"));
        assert!(validar_plazo(bien.0, bien.1, ahora, None).is_ok());
        // El fin puede ser justo ahora, pero no después.
        assert!(validar_plazo(momento("2026-11-29 08:00"), ahora, ahora, None).is_ok());
        let futuro = validar_plazo(momento("2026-11-29 08:00"), momento("2026-11-29 10:30"), ahora, None);
        assert_eq!(codigo_de(futuro.unwrap_err()), "fecha_futura");
        // 60 días atrás sí, 61 no.
        let limite = momento("2026-09-30 17:00");
        assert!(validar_plazo(limite, limite + Duration::hours(2), ahora, None).is_ok());
        let antiguo = momento("2026-09-29 17:00");
        let error = validar_plazo(antiguo, antiguo + Duration::hours(2), ahora, None).unwrap_err();
        assert_eq!(codigo_de(error), "fecha_muy_antigua");
        // Antes del ingreso.
        let error = validar_plazo(bien.0, bien.1, ahora, Some(fecha("2026-11-28"))).unwrap_err();
        assert_eq!(codigo_de(error), "antes_del_ingreso");
        assert!(validar_plazo(bien.0, bien.1, ahora, Some(fecha("2026-11-27"))).is_ok());
    }

    #[test]
    fn rango_de_semanas_va_de_lunes_a_domingo() {
        // 2026-11-27 es viernes: lunes 23 y domingo 29.
        let (desde, hasta) = rango_de_semanas(momento("2026-11-27 17:00"), momento("2026-11-27 20:00"));
        assert_eq!((desde, hasta), (fecha("2026-11-23"), fecha("2026-11-29")));
        // Cruza de domingo a lunes: dos semanas.
        let (desde, hasta) = rango_de_semanas(momento("2026-11-29 22:00"), momento("2026-11-30 02:00"));
        assert_eq!((desde, hasta), (fecha("2026-11-23"), fecha("2026-12-06")));
        // Un fin a la medianoche exacta del lunes no abre la semana siguiente.
        let (_, hasta) = rango_de_semanas(momento("2026-11-29 22:00"), momento("2026-11-30 00:00"));
        assert_eq!(hasta, fecha("2026-11-29"));
    }

    #[test]
    fn acumulado_agrupa_por_dia_y_por_semana() {
        let por_fecha = HashMap::from([
            (fecha("2026-11-23"), d("3")),
            (fecha("2026-11-25"), d("2.5")),
            (fecha("2026-12-01"), d("1")),
        ]);
        let acumulado = acumulado_previo(&por_fecha);
        assert_eq!(acumulado.por_dia[&fecha("2026-11-25")], d("2.5"));
        assert_eq!(acumulado.por_semana[&fecha("2026-11-23")], d("5.5"));
        assert_eq!(acumulado.por_semana[&fecha("2026-11-30")], d("1"));
    }

    #[test]
    fn codigos_de_periodo_y_tipo_de_dia_van_y_vienen() {
        for periodo in [Periodo::Diurno, Periodo::Nocturno] {
            assert_eq!(periodo_desde_codigo(codigo_de_periodo(periodo)), Some(periodo));
        }
        for tipo in [TipoDia::Laborable, TipoDia::DescansoODomingo, TipoDia::Feriado] {
            assert_eq!(tipo_de_dia_desde_codigo(codigo_de_tipo_dia(tipo)), Some(tipo));
        }
        assert_eq!(codigo_de_periodo(Periodo::Nocturno), "nocturno");
        assert_eq!(codigo_de_tipo_dia(TipoDia::DescansoODomingo), "descanso");
        assert_eq!(periodo_desde_codigo("x"), None);
        assert_eq!(tipo_de_dia_desde_codigo("x"), None);
    }

    #[test]
    fn advertencia_solo_si_algun_tramo_excede_el_tope() {
        let tramo = |horas: &str, excede_tope| Tramo {
            fecha: fecha("2026-11-27"),
            inicio: momento("2026-11-27 17:00"),
            fin: momento("2026-11-27 18:00"),
            horas: d(horas),
            periodo: Periodo::Diurno,
            tipo_dia: TipoDia::Laborable,
            factor_art33: d("1.25"),
            recargo_dia: d("0"),
            excede_tope,
            factor_total: d("1.25"),
            monto: d("0"),
        };
        assert!(advertencias_de(&[tramo("1", false)]).is_empty());
        let avisos = advertencias_de(&[tramo("1", false), tramo("1.5", true), tramo("0.5", true)]);
        assert_eq!(avisos.len(), 1);
        assert!(avisos[0].contains("art. 36") && avisos[0].contains(" 2 h"), "{}", avisos[0]);
    }
}
