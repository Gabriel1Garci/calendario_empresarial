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

/// Minutos de tardanza de una llegada, contados desde la entrada. Los permisos por horas aprobados que empiezan en
/// la entrada (o donde termina otro) se descuentan; llegar dentro de uno de ellos se rechaza con 409.
/// La llegada debe caer dentro del turno, no ser futura y haber pasado de la entrada (o del permiso).
pub fn minutos_de_tardanza(
    fecha: NaiveDate,
    entrada: NaiveTime,
    salida: NaiveTime,
    llegada: NaiveTime,
    permisos: &[(NaiveTime, NaiveTime)],
    ahora: NaiveDateTime,
) -> Result<u32, ErrorApi> {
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
    let mut tramos: Vec<(i64, i64)> = permisos
        .iter()
        .map(|(inicio, fin)| {
            let fin = match minutos_desde(entrada, *fin) {
                0 => MINUTOS_POR_DIA,
                minutos => minutos,
            };
            (minutos_desde(entrada, *inicio), fin)
        })
        .collect();
    tramos.sort_unstable();
    let cubierto_hasta = tramos
        .into_iter()
        .fold(0, |hasta, (inicio, fin)| if inicio <= hasta && fin > hasta { fin } else { hasta });
    if desde_entrada < cubierto_hasta {
        return Err(ErrorApi::Conflicto {
            codigo: "dia_ya_cubierto",
            mensaje: "La hora de llegada cae dentro de un permiso por horas aprobado.".into(),
        });
    }
    if desde_entrada == cubierto_hasta {
        return Err(llegada_invalida());
    }
    u32::try_from(desde_entrada - cubierto_hasta).map_err(|_| llegada_invalida())
}

/// Si un permiso por horas `desde`-`hasta` se cruza con los minutos de una tardanza: el tramo `[llegada - minutos, llegada)`.
pub fn permiso_cruza_tardanza(llegada: NaiveTime, minutos: u32, desde: NaiveTime, hasta: NaiveTime) -> bool {
    let minutos = i64::from(minutos);
    let largo_del_permiso = match minutos_desde(desde, hasta) {
        0 => MINUTOS_POR_DIA,
        largo => largo,
    };
    // Dos tramos circulares (módulo 24 h, así valen los turnos que cruzan medianoche) se cruzan si uno empieza
    // dentro del otro; empezar justo donde el otro termina no cuenta.
    let inicio_de_tardanza = (minutos_desde(NaiveTime::MIN, llegada) - minutos).rem_euclid(MINUTOS_POR_DIA);
    let permiso_desde_tardanza = (minutos_desde(NaiveTime::MIN, desde) - inicio_de_tardanza).rem_euclid(MINUTOS_POR_DIA);
    let tardanza_desde_permiso = (inicio_de_tardanza - minutos_desde(NaiveTime::MIN, desde)).rem_euclid(MINUTOS_POR_DIA);
    permiso_desde_tardanza < minutos || tardanza_desde_permiso < largo_del_permiso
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

    fn tardanza(llegada: NaiveTime, permisos: &[(NaiveTime, NaiveTime)]) -> Result<u32, ErrorApi> {
        minutos_de_tardanza(fecha(2026, 11, 20), hora(8, 0), hora(17, 0), llegada, permisos, despues())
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
            minutos_de_tardanza(fecha(2026, 11, 20), hora(22, 0), hora(5, 0), hora(0, 30), &[], despues()).unwrap();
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
        let resultado = minutos_de_tardanza(fecha(2026, 11, 20), hora(8, 0), hora(17, 0), hora(9, 30), &[], ahora);
        assert_eq!(codigo(resultado), "hora_llegada_invalida");
    }

    #[test]
    fn permiso_y_tardanza_se_cruzan() {
        // Tardanza 08:00-09:30 (llega 09:30, 90 minutos).
        assert!(permiso_cruza_tardanza(hora(9, 30), 90, hora(9, 0), hora(10, 0)));
        assert!(permiso_cruza_tardanza(hora(9, 30), 90, hora(8, 0), hora(8, 30)));
        assert!(!permiso_cruza_tardanza(hora(9, 30), 90, hora(9, 30), hora(10, 0)), "tocarse en el borde se permite");
        assert!(!permiso_cruza_tardanza(hora(9, 30), 90, hora(7, 0), hora(8, 0)));
        assert!(!permiso_cruza_tardanza(hora(9, 30), 90, hora(11, 0), hora(12, 0)));
    }

    #[test]
    fn permiso_y_tardanza_cruzando_medianoche() {
        // Tardanza 22:00-00:30 (llega 00:30, 150 minutos).
        assert!(permiso_cruza_tardanza(hora(0, 30), 150, hora(23, 0), hora(1, 0)));
        assert!(permiso_cruza_tardanza(hora(0, 30), 150, hora(0, 0), hora(0, 15)));
        assert!(!permiso_cruza_tardanza(hora(0, 30), 150, hora(0, 30), hora(1, 30)));
        assert!(!permiso_cruza_tardanza(hora(0, 30), 150, hora(21, 0), hora(22, 0)));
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
