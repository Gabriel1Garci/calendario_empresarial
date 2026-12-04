//! Patrón Reglas puras (sin base de datos ni HTTP): plazo de un registro, minutos de una tardanza y
//! transiciones de estado de una incidencia.

use chrono::{Duration, NaiveDate, NaiveDateTime, NaiveTime, Timelike};
use serde::{Deserialize, Serialize};

use crate::error::ErrorApi;

/// Días hacia atrás que se admiten para registrar un hecho.
const MAXIMO_DIAS_ATRAS: i64 = 60;
/// Días calendario máximos de una ausencia.
const MAXIMO_DIAS_DE_AUSENCIA: i64 = 31;
/// Minutos de un día completo.
const MINUTOS_POR_DIA: i64 = 24 * 60;
/// Minutos máximos de una tardanza (6 horas); más que eso se registra como ausencia.
pub const MINUTOS_MAXIMOS_TARDANZA: u32 = 360;

/// Estado de una incidencia: registrada espera a RRHH; las otras dos son decisiones finales.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EstadoIncidencia {
    Registrada,
    Justificada,
    Injustificada,
}

impl EstadoIncidencia {
    /// Texto que se guarda en la columna `estado` y se envía al cliente.
    pub fn codigo(self) -> &'static str {
        match self {
            EstadoIncidencia::Registrada => "registrada",
            EstadoIncidencia::Justificada => "justificada",
            EstadoIncidencia::Injustificada => "injustificada",
        }
    }
}

impl TryFrom<String> for EstadoIncidencia {
    type Error = String;

    /// Convierte el texto de la columna `estado` (sqlx lee el ENUM de MariaDB como texto).
    fn try_from(texto: String) -> Result<Self, Self::Error> {
        match texto.as_str() {
            "registrada" => Ok(EstadoIncidencia::Registrada),
            "justificada" => Ok(EstadoIncidencia::Justificada),
            "injustificada" => Ok(EstadoIncidencia::Injustificada),
            otro => Err(format!("estado de incidencia desconocido: {otro}")),
        }
    }
}

/// Lo que RRHH decide sobre una incidencia registrada.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Decision {
    Justificada,
    Injustificada,
}

impl Decision {
    /// Estado final al que lleva esta decisión.
    pub fn estado(self) -> EstadoIncidencia {
        match self {
            Decision::Justificada => EstadoIncidencia::Justificada,
            Decision::Injustificada => EstadoIncidencia::Injustificada,
        }
    }
}

/// Tipo de incidencia: una ausencia de uno o más días o la tardanza de un día.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TipoIncidencia {
    Ausencia,
    Tardanza,
}

impl TipoIncidencia {
    /// Texto que se guarda en la columna `tipo`.
    pub fn codigo(self) -> &'static str {
        match self {
            TipoIncidencia::Ausencia => "ausencia",
            TipoIncidencia::Tardanza => "tardanza",
        }
    }
}

impl TryFrom<String> for TipoIncidencia {
    type Error = String;

    /// Convierte el texto de la columna `tipo` (sqlx lee el ENUM de MariaDB como texto).
    fn try_from(texto: String) -> Result<Self, Self::Error> {
        match texto.as_str() {
            "ausencia" => Ok(TipoIncidencia::Ausencia),
            "tardanza" => Ok(TipoIncidencia::Tardanza),
            otro => Err(format!("tipo de incidencia desconocido: {otro}")),
        }
    }
}

/// Error 400 con el código y el mensaje dados.
fn invalido(codigo: &'static str, mensaje: &str) -> ErrorApi {
    ErrorApi::Validacion { codigo, mensaje: mensaje.into() }
}

/// Valida el período de un registro: rango coherente de máximo 31 días, sin fechas futuras, hasta 60 días atrás
/// y nunca antes de la fecha de ingreso.
pub fn validar_periodo(
    inicio: NaiveDate,
    fin: NaiveDate,
    hoy: NaiveDate,
    ingreso: Option<NaiveDate>,
) -> Result<(), ErrorApi> {
    if fin < inicio || (fin - inicio).num_days() + 1 > MAXIMO_DIAS_DE_AUSENCIA {
        return Err(invalido("rango_invalido", "La fecha final no puede ser anterior a la inicial ni el rango superar 31 días."));
    }
    if fin > hoy {
        return Err(invalido("fecha_futura", "Solo se registran hechos que ya ocurrieron."));
    }
    if inicio < hoy - Duration::days(MAXIMO_DIAS_ATRAS) {
        return Err(invalido("fecha_muy_antigua", "Solo se registran hechos de los últimos 60 días."));
    }
    if ingreso.is_some_and(|ingreso| inicio < ingreso) {
        return Err(invalido("antes_del_ingreso", "La fecha es anterior al ingreso de la persona."));
    }
    Ok(())
}

/// Minutos transcurridos desde `entrada` hasta `hora`, módulo 24 h (así funcionan los turnos que cruzan medianoche).
fn minutos_desde(entrada: NaiveTime, hora: NaiveTime) -> i64 {
    let del_dia = |valor: NaiveTime| i64::from(valor.hour() * 60 + valor.minute());
    (del_dia(hora) - del_dia(entrada)).rem_euclid(MINUTOS_POR_DIA)
}

/// Una tardanza ya calculada: desde cuándo se cuenta y cuántos minutos son.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tardanza {
    /// Momento desde el que se cuenta: la entrada o el fin de los permisos encadenados al inicio.
    pub hora_inicio: NaiveTime,
    /// Minutos de [entrada, llegada) menos la unión de los permisos por horas aprobados que caen dentro.
    pub minutos: u32,
}

/// Tramos `(inicio, fin)` en minutos desde la entrada, unidos cuando se solapan o se tocan.
fn unir_permisos(entrada: NaiveTime, permisos: &[(NaiveTime, NaiveTime)]) -> Vec<(i64, i64)> {
    let mut tramos: Vec<(i64, i64)> = permisos
        .iter()
        .map(|(inicio, fin)| {
            let inicio = minutos_desde(entrada, *inicio);
            let fin = minutos_desde(entrada, *fin);
            (inicio, if fin <= inicio { MINUTOS_POR_DIA } else { fin })
        })
        .collect();
    tramos.sort_unstable();
    let mut unidos: Vec<(i64, i64)> = Vec::new();
    for (inicio, fin) in tramos {
        match unidos.last_mut() {
            Some(ultimo) if inicio <= ultimo.1 => ultimo.1 = ultimo.1.max(fin),
            _ => unidos.push((inicio, fin)),
        }
    }
    unidos
}

/// Calcula la tardanza de una llegada: los minutos desde la entrada menos la unión de los permisos por horas aprobados
/// que caen antes de la llegada (al inicio o a mitad). Llegar dentro de uno de ellos se rechaza con 409.
/// La llegada debe caer dentro del turno, no ser futura y dejar al menos un minuto sin cubrir.
pub fn calcular_tardanza(
    fecha: NaiveDate,
    entrada: NaiveTime,
    salida: NaiveTime,
    llegada: NaiveTime,
    permisos: &[(NaiveTime, NaiveTime)],
    ahora: NaiveDateTime,
) -> Result<Tardanza, ErrorApi> {
    let duracion = match minutos_desde(entrada, salida) {
        0 => MINUTOS_POR_DIA,
        minutos => minutos,
    };
    let desde_entrada = minutos_desde(entrada, llegada);
    let llegada_invalida = || invalido("hora_llegada_invalida", "La hora de llegada debe estar dentro del turno y ser posterior a la entrada.");
    if desde_entrada >= duracion {
        return Err(llegada_invalida());
    }
    if fecha.and_time(entrada) + Duration::minutes(desde_entrada) > ahora {
        return Err(llegada_invalida());
    }
    let unidos = unir_permisos(entrada, permisos);
    if unidos.iter().any(|(inicio, fin)| *inicio < desde_entrada && desde_entrada < *fin) {
        return Err(ErrorApi::Conflicto {
            codigo: "dia_ya_cubierto",
            mensaje: "La hora de llegada cae dentro de un permiso por horas aprobado.".into(),
        });
    }
    let cubierto: i64 = unidos.iter().map(|(inicio, fin)| (*fin).min(desde_entrada) - (*inicio).min(desde_entrada)).sum();
    let minutos = u32::try_from(desde_entrada - cubierto).ok().filter(|minutos| *minutos > 0).ok_or_else(llegada_invalida)?;
    if minutos > MINUTOS_MAXIMOS_TARDANZA {
        return Err(invalido("tardanza_excede_6_horas", "Más de 6 horas de retraso se registra como ausencia."));
    }
    let inicio_contado = unidos.first().filter(|(inicio, _)| *inicio == 0).map_or(0, |(_, fin)| *fin);
    let hora_inicio = entrada.overflowing_add_signed(Duration::minutes(inicio_contado)).0;
    Ok(Tardanza { hora_inicio, minutos })
}

/// Si un permiso por horas `desde`-`hasta` se cruza con el tramo de una tardanza `[hora_inicio, llegada)`;
/// tocarse en el borde no cuenta.
pub fn permiso_cruza_tardanza(hora_inicio: NaiveTime, llegada: NaiveTime, desde: NaiveTime, hasta: NaiveTime) -> bool {
    let largo_de = |inicio: NaiveTime, fin: NaiveTime| match minutos_desde(inicio, fin) {
        0 => MINUTOS_POR_DIA,
        largo => largo,
    };
    // Dos tramos circulares (módulo 24 h, así valen los turnos que cruzan medianoche) se cruzan si uno empieza
    // dentro del otro.
    minutos_desde(hora_inicio, desde) < largo_de(hora_inicio, llegada) || minutos_desde(desde, hora_inicio) < largo_de(desde, hasta)
}

/// Estado al que pasa una incidencia con la decisión de RRHH; solo se decide lo registrado.
pub fn siguiente_estado(actual: EstadoIncidencia, decision: Decision) -> Result<EstadoIncidencia, ErrorApi> {
    match actual {
        EstadoIncidencia::Registrada => Ok(decision.estado()),
        _ => Err(ErrorApi::Conflicto {
            codigo: "transicion_invalida",
            mensaje: "Esa incidencia ya fue decidida.".into(),
        }),
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn fecha(anio: i32, mes: u32, dia: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(anio, mes, dia).expect("fecha válida")
    }

    fn hora(h: u32, m: u32) -> NaiveTime {
        NaiveTime::from_hms_opt(h, m, 0).expect("hora válida")
    }

    fn codigo(resultado: Result<impl std::fmt::Debug, ErrorApi>) -> &'static str {
        match resultado.expect_err("se esperaba un error") {
            ErrorApi::Validacion { codigo, .. } | ErrorApi::Conflicto { codigo, .. } => codigo,
            otro => panic!("error inesperado: {otro:?}"),
        }
    }

    const HOY: (i32, u32, u32) = (2026, 11, 29);

    fn hoy() -> NaiveDate {
        fecha(HOY.0, HOY.1, HOY.2)
    }

    /// "Ahora" lejano: el día siguiente a la fecha de prueba del turno, para que la llegada no sea futura.
    fn despues() -> NaiveDateTime {
        fecha(2026, 12, 31).and_hms_opt(12, 0, 0).expect("hora válida")
    }

    fn calculo(llegada: NaiveTime, permisos: &[(NaiveTime, NaiveTime)]) -> Result<Tardanza, ErrorApi> {
        calcular_tardanza(fecha(2026, 11, 20), hora(8, 0), hora(17, 0), llegada, permisos, despues())
    }

    fn tardanza(llegada: NaiveTime, permisos: &[(NaiveTime, NaiveTime)]) -> Result<u32, ErrorApi> {
        calculo(llegada, permisos).map(|tardanza| tardanza.minutos)
    }

    #[test]
    fn periodo_valido_y_sus_limites() {
        assert!(validar_periodo(hoy(), hoy(), hoy(), None).is_ok());
        assert_eq!(codigo(validar_periodo(hoy(), hoy() + chrono::Duration::days(1), hoy(), None)), "fecha_futura");
        let hace = |dias| hoy() - chrono::Duration::days(dias);
        assert!(validar_periodo(hace(60), hace(60), hoy(), None).is_ok());
        assert_eq!(codigo(validar_periodo(hace(61), hace(61), hoy(), None)), "fecha_muy_antigua");
        assert!(validar_periodo(hace(30), hoy(), hoy(), None).is_ok());
        assert_eq!(codigo(validar_periodo(hace(31), hoy(), hoy(), None)), "rango_invalido");
        assert_eq!(codigo(validar_periodo(hoy(), hace(1), hoy(), None)), "rango_invalido");
        assert_eq!(codigo(validar_periodo(hace(5), hace(5), hoy(), Some(hace(4)))), "antes_del_ingreso");
        assert!(validar_periodo(hace(5), hace(5), hoy(), Some(hace(5))).is_ok());
    }

    #[test]
    fn minutos_desde_la_entrada() {
        assert_eq!(tardanza(hora(9, 30), &[]).unwrap(), 90);
    }

    #[test]
    fn tardanza_de_6_horas_pasa_y_de_361_minutos_no() {
        assert_eq!(tardanza(hora(14, 0), &[]).unwrap(), 360);
        let excedida = tardanza(hora(14, 1), &[]);
        assert_eq!(codigo(excedida), "tardanza_excede_6_horas");
        match calculo(hora(14, 1), &[]) {
            Err(ErrorApi::Validacion { mensaje, .. }) => {
                assert_eq!(mensaje, "Más de 6 horas de retraso se registra como ausencia.")
            }
            otro => panic!("se esperaba error de validación, llegó {otro:?}"),
        }
    }

    #[test]
    fn puntual_o_antes_se_rechaza() {
        assert_eq!(codigo(tardanza(hora(8, 0), &[])), "hora_llegada_invalida");
        assert_eq!(codigo(tardanza(hora(7, 0), &[])), "hora_llegada_invalida");
    }

    #[test]
    fn llegada_despues_de_la_salida_se_rechaza() {
        assert_eq!(codigo(tardanza(hora(17, 0), &[])), "hora_llegada_invalida");
        assert_eq!(codigo(tardanza(hora(18, 30), &[])), "hora_llegada_invalida");
    }

    #[test]
    fn turno_nocturno_cruza_medianoche() {
        let minutos =
            calcular_tardanza(fecha(2026, 11, 20), hora(22, 0), hora(5, 0), hora(0, 30), &[], despues()).unwrap().minutos;
        assert_eq!(minutos, 150);
    }

    #[test]
    fn permiso_al_inicio_descuenta() {
        assert_eq!(tardanza(hora(9, 30), &[(hora(8, 0), hora(9, 0))]).unwrap(), 30);
    }

    #[test]
    fn permisos_encadenados_al_inicio() {
        let permisos = [(hora(9, 0), hora(10, 0)), (hora(8, 0), hora(9, 0))];
        assert_eq!(tardanza(hora(10, 30), &permisos).unwrap(), 30);
    }

    #[test]
    fn permiso_a_media_manana_no_cambia_nada() {
        assert_eq!(tardanza(hora(9, 30), &[(hora(11, 0), hora(12, 0))]).unwrap(), 90);
    }

    #[test]
    fn llegada_dentro_del_permiso_se_rechaza() {
        assert_eq!(codigo(tardanza(hora(8, 30), &[(hora(8, 0), hora(9, 0))])), "dia_ya_cubierto");
    }

    #[test]
    fn llegada_futura_se_rechaza() {
        let ahora = fecha(2026, 11, 20).and_hms_opt(9, 0, 0).expect("hora válida");
        let resultado = calcular_tardanza(fecha(2026, 11, 20), hora(8, 0), hora(17, 0), hora(9, 30), &[], ahora);
        assert_eq!(codigo(resultado), "hora_llegada_invalida");
    }

    #[test]
    fn permiso_y_tardanza_se_cruzan() {
        // Tardanza 08:00-09:30.
        let cruza = |desde, hasta| permiso_cruza_tardanza(hora(8, 0), hora(9, 30), desde, hasta);
        assert!(cruza(hora(9, 0), hora(10, 0)));
        assert!(cruza(hora(8, 0), hora(8, 30)));
        assert!(!cruza(hora(9, 30), hora(10, 0)), "tocarse en el borde se permite");
        assert!(!cruza(hora(7, 0), hora(8, 0)));
        assert!(!cruza(hora(11, 0), hora(12, 0)));
    }

    #[test]
    fn permiso_y_tardanza_cruzando_medianoche() {
        // Tardanza 22:00-00:30.
        let cruza = |desde, hasta| permiso_cruza_tardanza(hora(22, 0), hora(0, 30), desde, hasta);
        assert!(cruza(hora(23, 0), hora(1, 0)));
        assert!(cruza(hora(0, 0), hora(0, 15)));
        assert!(!cruza(hora(0, 30), hora(1, 30)));
        assert!(!cruza(hora(21, 0), hora(22, 0)));
    }

    #[test]
    fn el_tramo_de_la_tardanza_empieza_donde_terminan_los_permisos_del_inicio() {
        // Entrada 08:00, permiso 08:00-09:00, llegada 09:30: la tardanza va de 09:00 a 09:30.
        assert!(!permiso_cruza_tardanza(hora(9, 0), hora(9, 30), hora(8, 0), hora(9, 0)));
        assert!(permiso_cruza_tardanza(hora(9, 0), hora(9, 30), hora(9, 15), hora(9, 45)));
    }

    #[test]
    fn permiso_a_mitad_se_descuenta() {
        // 08:00 a 10:30 son 150 minutos; el permiso 09:00-10:00 cubre 60.
        let tardanza = calculo(hora(10, 30), &[(hora(9, 0), hora(10, 0))]).unwrap();
        assert_eq!(tardanza, Tardanza { hora_inicio: hora(8, 0), minutos: 90 });
    }

    #[test]
    fn permisos_a_mitad_que_se_solapan_o_se_tocan_se_unen() {
        // 09:00-10:00 y 09:30-10:30 se solapan (cubren 90); llegada 11:00 son 180 minutos.
        let solapados = [(hora(9, 0), hora(10, 0)), (hora(9, 30), hora(10, 30))];
        assert_eq!(tardanza(hora(11, 0), &solapados).unwrap(), 90);
        // 09:00-10:00 y 10:00-11:00 se tocan (cubren 120); llegada 12:00 son 240 minutos.
        let tocandose = [(hora(10, 0), hora(11, 0)), (hora(9, 0), hora(10, 0))];
        assert_eq!(tardanza(hora(12, 0), &tocandose).unwrap(), 120);
    }

    #[test]
    fn un_permiso_al_inicio_y_otro_a_mitad() {
        let permisos = [(hora(10, 0), hora(11, 0)), (hora(8, 0), hora(9, 0))];
        let tardanza = calculo(hora(12, 0), &permisos).unwrap();
        assert_eq!(tardanza, Tardanza { hora_inicio: hora(9, 0), minutos: 120 });
    }

    #[test]
    fn permiso_que_termina_despues_de_la_llegada_da_dia_ya_cubierto() {
        assert_eq!(codigo(calculo(hora(9, 30), &[(hora(9, 0), hora(10, 0))])), "dia_ya_cubierto");
    }

    #[test]
    fn permiso_posterior_a_la_llegada_no_cuenta() {
        let tardanza = calculo(hora(9, 30), &[(hora(9, 30), hora(10, 0)), (hora(11, 0), hora(12, 0))]).unwrap();
        assert_eq!(tardanza, Tardanza { hora_inicio: hora(8, 0), minutos: 90 });
    }

    #[test]
    fn turno_nocturno_con_permiso_pasada_la_medianoche() {
        // Entrada 22:00, permiso 00:00-01:00, llegada 02:00: son 240 minutos y el permiso cubre 60.
        let tardanza =
            calcular_tardanza(fecha(2026, 11, 20), hora(22, 0), hora(5, 0), hora(2, 0), &[(hora(0, 0), hora(1, 0))], despues())
                .unwrap();
        assert_eq!(tardanza, Tardanza { hora_inicio: hora(22, 0), minutos: 180 });
    }

    #[test]
    fn solo_se_decide_lo_registrado() {
        assert_eq!(
            siguiente_estado(EstadoIncidencia::Registrada, Decision::Justificada).unwrap(),
            EstadoIncidencia::Justificada
        );
        assert_eq!(
            siguiente_estado(EstadoIncidencia::Registrada, Decision::Injustificada).unwrap(),
            EstadoIncidencia::Injustificada
        );
        assert_eq!(
            codigo(siguiente_estado(EstadoIncidencia::Justificada, Decision::Injustificada)),
            "transicion_invalida"
        );
        assert_eq!(
            codigo(siguiente_estado(EstadoIncidencia::Injustificada, Decision::Justificada)),
            "transicion_invalida"
        );
    }
}
