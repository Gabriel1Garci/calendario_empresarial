//! Patrón Reglas de dominio puras: período del panel, conversión de franjas a horas, antigüedad de las solicitudes
//! pendientes y orden del ranking, sin base de datos ni HTTP, para probarlas con números exactos.

use chrono::{Datelike, NaiveDate, NaiveDateTime};
use rust_decimal::{Decimal, RoundingStrategy};

use crate::error::ErrorApi;
use crate::gerencia::modelo::FilaRanking;

/// Una solicitud pendiente se considera antigua cuando espera más de 48 horas.
const HORAS_PARA_SER_ANTIGUA: i64 = 48;

/// Error 400 de un período mal pedido.
fn periodo_invalido() -> ErrorApi {
    ErrorApi::Validacion {
        codigo: "periodo_invalido",
        mensaje: "El período debe traer año (2000 a 2100) y mes (1 a 12) juntos, o ninguno.".into(),
    }
}

/// Primer y último día del mes (el mes ya viene validado entre 1 y 12).
pub fn rango_del_mes(anio: i32, mes: u32) -> (NaiveDate, NaiveDate) {
    let primero = NaiveDate::from_ymd_opt(anio, mes, 1).expect("mes y año validados");
    let siguiente = if mes == 12 { NaiveDate::from_ymd_opt(anio + 1, 1, 1) } else { NaiveDate::from_ymd_opt(anio, mes + 1, 1) };
    let ultimo = siguiente.and_then(|fecha| fecha.pred_opt()).expect("el mes siguiente existe");
    (primero, ultimo)
}

/// Año y mes del panel: sin ninguno de los dos, el mes de `hoy`; con solo uno o fuera de rango, 400 `periodo_invalido`.
pub fn validar_periodo(anio: Option<i32>, mes: Option<u32>, hoy: NaiveDate) -> Result<(i32, u32), ErrorApi> {
    match (anio, mes) {
        (None, None) => Ok((hoy.year(), hoy.month())),
        (Some(anio), Some(mes)) if (2000..=2100).contains(&anio) && (1..=12).contains(&mes) => Ok((anio, mes)),
        _ => Err(periodo_invalido()),
    }
}

/// Horas de un permiso por horas: cada franja dura media hora.
pub fn horas_de_franjas(franjas: i64) -> Decimal {
    Decimal::from(franjas) / Decimal::from(2)
}

/// Decimal como texto con exactamente 2 decimales ("1.50"), la forma en que viaja todo número del panel.
pub fn a_texto(valor: Decimal) -> String {
    format!("{:.2}", valor.round_dp_with_strategy(2, RoundingStrategy::MidpointAwayFromZero))
}

/// Indica si la solicitud lleva esperando más de 48 horas (justo 48 horas todavía no cuenta).
pub fn mas_de_dos_dias(enviada_en: NaiveDateTime, ahora_utc: NaiveDateTime) -> bool {
    (ahora_utc - enviada_en).num_seconds() > HORAS_PARA_SER_ANTIGUA * 3600
}

/// Días completos que lleva esperando la solicitud (nunca negativo).
pub fn dias_esperando(enviada_en: NaiveDateTime, ahora_utc: NaiveDateTime) -> i64 {
    (ahora_utc - enviada_en).num_days().max(0)
}

/// Ordena el ranking: ausencias (justificadas e injustificadas) de mayor a menor; en empate tardanzas, minutos,
/// permisos (días y horas) y por último el nombre de la A a la Z.
pub fn ordenar_ranking(filas: &mut [FilaRanking]) {
    filas.sort_by(|a, b| {
        let ausencias = |fila: &FilaRanking| fila.ausencias_justificadas + fila.ausencias_injustificadas;
        // Solo un escalado: se multiplican los días por 2 para sumarlos a las franjas y comparar en enteros.
        let permisos = |fila: &FilaRanking| fila.dias_permiso * 2 + fila.franjas_permiso;
        ausencias(b)
            .cmp(&ausencias(a))
            .then_with(|| b.tardanzas.cmp(&a.tardanzas))
            .then_with(|| b.minutos_tardanza.cmp(&a.minutos_tardanza))
            .then_with(|| permisos(b).cmp(&permisos(a)))
            .then_with(|| a.nombre_completo.cmp(&b.nombre_completo))
    });
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::str::FromStr;

    fn fecha(anio: i32, mes: u32, dia: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(anio, mes, dia).unwrap()
    }

    fn momento(dia: u32, hora: u32, minuto: u32, segundo: u32) -> NaiveDateTime {
        fecha(2026, 12, dia).and_hms_opt(hora, minuto, segundo).unwrap()
    }

    fn fila(nombre: &str, ausencias: (i64, i64), tardanzas: (i64, i64), permisos: (i64, i64)) -> FilaRanking {
        FilaRanking {
            persona_id: 1,
            nombre_completo: nombre.into(),
            departamento_id: None,
            departamento_nombre: None,
            ausencias_justificadas: ausencias.0,
            ausencias_injustificadas: ausencias.1,
            tardanzas: tardanzas.0,
            minutos_tardanza: tardanzas.1,
            dias_permiso: permisos.0,
            franjas_permiso: permisos.1,
        }
    }

    #[test]
    fn rango_de_febrero_y_bisiesto() {
        assert_eq!(rango_del_mes(2026, 2), (fecha(2026, 2, 1), fecha(2026, 2, 28)));
        assert_eq!(rango_del_mes(2028, 2), (fecha(2028, 2, 1), fecha(2028, 2, 29)));
        assert_eq!(rango_del_mes(2026, 12), (fecha(2026, 12, 1), fecha(2026, 12, 31)));
    }

    #[test]
    fn periodo_por_defecto_y_errores() {
        let hoy = fecha(2026, 12, 5);
        assert_eq!(validar_periodo(None, None, hoy).unwrap(), (2026, 12));
        assert_eq!(validar_periodo(Some(2026), Some(11), hoy).unwrap(), (2026, 11));
        for (anio, mes) in [(Some(2026), None), (None, Some(5)), (Some(2026), Some(0)), (Some(2026), Some(13)), (Some(1999), Some(5))] {
            match validar_periodo(anio, mes, hoy) {
                Err(ErrorApi::Validacion { codigo, .. }) => assert_eq!(codigo, "periodo_invalido"),
                otro => panic!("se esperaba periodo_invalido para {anio:?}/{mes:?}, llegó {otro:?}"),
            }
        }
    }

    #[test]
    fn horas_de_franjas_vale_media_hora() {
        assert_eq!(horas_de_franjas(3), Decimal::from_str("1.50").unwrap());
        assert_eq!(horas_de_franjas(0), Decimal::ZERO);
    }

    #[test]
    fn decimales_con_dos_posiciones() {
        assert_eq!(a_texto(Decimal::from_str("1.5").unwrap()), "1.50");
        assert_eq!(a_texto(Decimal::from(-2)), "-2.00");
        assert_eq!(a_texto(Decimal::from_str("12.505").unwrap()), "12.51");
    }

    #[test]
    fn mas_de_dos_dias_en_el_borde() {
        let enviada = momento(1, 13, 0, 0);
        assert!(!mas_de_dos_dias(enviada, momento(3, 13, 0, 0)));
        assert!(mas_de_dos_dias(enviada, momento(3, 13, 0, 1)));
    }

    #[test]
    fn dias_esperando_cuenta_dias_completos() {
        let enviada = momento(1, 13, 0, 0);
        assert_eq!(dias_esperando(enviada, momento(4, 12, 0, 0)), 2); // 71 horas
        assert_eq!(dias_esperando(enviada, momento(1, 14, 0, 0)), 0);
    }

    #[test]
    fn orden_del_ranking() {
        let mut filas = vec![
            fila("Zoe", (1, 0), (0, 0), (0, 0)),
            fila("Ana", (0, 2), (0, 0), (0, 0)),
            fila("Beto", (1, 1), (0, 0), (0, 0)),
            fila("Carla", (1, 1), (2, 10), (0, 0)),
            fila("Diego", (1, 1), (2, 30), (0, 0)),
            fila("Elena", (1, 1), (2, 30), (0, 2)),
            fila("Dora", (1, 1), (2, 30), (0, 2)),
            fila("Fede", (1, 1), (2, 30), (1, 0)),
        ];
        ordenar_ranking(&mut filas);
        let nombres: Vec<&str> = filas.iter().map(|fila| fila.nombre_completo.as_str()).collect();
        // Siete personas con 2 ausencias: desempatan tardanzas (Ana y Beto sin ninguna), minutos (Carla con menos), permisos
        // (Diego sin permisos) y nombre (Dora, Elena y Fede empatan en todo). Zoe, con 1 ausencia, va al final.
        assert_eq!(nombres, ["Dora", "Elena", "Fede", "Diego", "Carla", "Ana", "Beto", "Zoe"]);
    }
}
