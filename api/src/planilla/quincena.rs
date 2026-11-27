//! Quincenas del calendario (1–15 y 16–fin de mes) como objeto de valor inmutable.
//! Patrón Objeto de Valor: `Quincena` se compara, ordena y copia por su contenido.

use chrono::{Datelike, NaiveDate};
use serde::{Deserialize, Serialize};

use crate::error::ErrorApi;

/// Abreviaturas de los meses en español, usadas en las etiquetas de los recibos.
const MESES_ABREVIADOS: [&str; 12] = ["ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sep", "oct", "nov", "dic"];

/// Mitad del mes: la primera va del 1 al 15 y la segunda del 16 al último día.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MitadMes {
    Primera,
    Segunda,
}

/// Una quincena concreta: año, mes (1–12) y mitad.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Quincena {
    pub anio: i32,
    pub mes: u32,
    pub mitad: MitadMes,
}

impl Quincena {
    /// Crea una quincena validando que el mes esté entre 1 y 12 y el año entre 1900 y 9999.
    pub fn nueva(anio: i32, mes: u32, mitad: MitadMes) -> Result<Self, ErrorApi> {
        if !(1..=12).contains(&mes) || !(1900..=9999).contains(&anio) {
            return Err(ErrorApi::Validacion {
                codigo: "quincena_invalida",
                mensaje: format!("La quincena {mes}/{anio} no es válida."),
            });
        }
        Ok(Quincena { anio, mes, mitad })
    }

    /// Primer día de la quincena (día 1 o día 16).
    pub fn inicio(&self) -> NaiveDate {
        let dia = match self.mitad {
            MitadMes::Primera => 1,
            MitadMes::Segunda => 16,
        };
        NaiveDate::from_ymd_opt(self.anio, self.mes, dia).expect("quincena validada")
    }

    /// Último día de la quincena (día 15 o último día del mes, incluido febrero bisiesto).
    pub fn fin(&self) -> NaiveDate {
        match self.mitad {
            MitadMes::Primera => NaiveDate::from_ymd_opt(self.anio, self.mes, 15).expect("quincena validada"),
            MitadMes::Segunda => {
                let (anio_sig, mes_sig) = if self.mes == 12 { (self.anio + 1, 1) } else { (self.anio, self.mes + 1) };
                NaiveDate::from_ymd_opt(anio_sig, mes_sig, 1).expect("quincena validada").pred_opt().expect("fecha válida")
            }
        }
    }

    /// Quincena a la que pertenece una fecha.
    pub fn de_fecha(fecha: NaiveDate) -> Self {
        let mitad = if fecha.day() <= 15 { MitadMes::Primera } else { MitadMes::Segunda };
        Quincena { anio: fecha.year(), mes: fecha.month(), mitad }
    }

    /// Quincena que viene justo después de esta.
    pub fn siguiente(&self) -> Self {
        match self.mitad {
            MitadMes::Primera => Quincena { mitad: MitadMes::Segunda, ..*self },
            MitadMes::Segunda if self.mes == 12 => Quincena { anio: self.anio + 1, mes: 1, mitad: MitadMes::Primera },
            MitadMes::Segunda => Quincena { mes: self.mes + 1, mitad: MitadMes::Primera, ..*self },
        }
    }

    /// Dice si la fecha cae dentro de la quincena (ambos extremos incluidos).
    pub fn contiene(&self, fecha: NaiveDate) -> bool {
        self.inicio() <= fecha && fecha <= self.fin()
    }

    /// Etiqueta en español para recibos, por ejemplo "1–15 nov 2026" o "16–30 nov 2026".
    pub fn etiqueta(&self) -> String {
        let mes = MESES_ABREVIADOS[(self.mes - 1) as usize];
        format!("{}–{} {} {}", self.inicio().day(), self.fin().day(), mes, self.anio)
    }
}

/// Días calendario del rango `desde..=hasta` que caen dentro de la quincena (incluye fines de semana).
pub fn dias_de_rango_en_quincena(desde: NaiveDate, hasta: NaiveDate, quincena: Quincena) -> u32 {
    let inicio = desde.max(quincena.inicio());
    let fin = hasta.min(quincena.fin());
    if inicio > fin {
        return 0;
    }
    ((fin - inicio).num_days() + 1) as u32
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn fecha(anio: i32, mes: u32, dia: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(anio, mes, dia).unwrap()
    }

    #[test]
    fn primera_quincena_va_del_1_al_15() {
        let q = Quincena::nueva(2026, 11, MitadMes::Primera).unwrap();
        assert_eq!(q.inicio(), fecha(2026, 11, 1));
        assert_eq!(q.fin(), fecha(2026, 11, 15));
    }

    #[test]
    fn segunda_quincena_de_febrero_normal_termina_el_28() {
        let q = Quincena::nueva(2026, 2, MitadMes::Segunda).unwrap();
        assert_eq!(q.inicio(), fecha(2026, 2, 16));
        assert_eq!(q.fin(), fecha(2026, 2, 28));
    }

    #[test]
    fn segunda_quincena_de_febrero_bisiesto_termina_el_29() {
        let q = Quincena::nueva(2028, 2, MitadMes::Segunda).unwrap();
        assert_eq!(q.inicio(), fecha(2028, 2, 16));
        assert_eq!(q.fin(), fecha(2028, 2, 29));
    }

    #[test]
    fn segunda_quincena_de_diciembre_termina_el_31_y_sigue_enero() {
        let q = Quincena::nueva(2026, 12, MitadMes::Segunda).unwrap();
        assert_eq!(q.fin(), fecha(2026, 12, 31));
        assert_eq!(q.siguiente(), Quincena::nueva(2027, 1, MitadMes::Primera).unwrap());
    }

    #[test]
    fn siguiente_de_primera_es_segunda_del_mismo_mes() {
        let q = Quincena::nueva(2026, 11, MitadMes::Primera).unwrap();
        assert_eq!(q.siguiente(), Quincena::nueva(2026, 11, MitadMes::Segunda).unwrap());
    }

    #[test]
    fn de_fecha_usa_el_dia_15_como_limite() {
        assert_eq!(Quincena::de_fecha(fecha(2026, 11, 15)), Quincena::nueva(2026, 11, MitadMes::Primera).unwrap());
        assert_eq!(Quincena::de_fecha(fecha(2026, 11, 16)), Quincena::nueva(2026, 11, MitadMes::Segunda).unwrap());
    }

    #[test]
    fn contiene_incluye_los_extremos() {
        let q = Quincena::nueva(2026, 11, MitadMes::Segunda).unwrap();
        assert!(q.contiene(fecha(2026, 11, 16)));
        assert!(q.contiene(fecha(2026, 11, 30)));
        assert!(!q.contiene(fecha(2026, 11, 15)));
        assert!(!q.contiene(fecha(2026, 12, 1)));
    }

    #[test]
    fn mes_invalido_da_error_de_validacion() {
        for mes in [0, 13] {
            match Quincena::nueva(2026, mes, MitadMes::Primera) {
                Err(ErrorApi::Validacion { codigo, .. }) => assert_eq!(codigo, "quincena_invalida"),
                otro => panic!("se esperaba error de validación, llegó {otro:?}"),
            }
        }
    }

    #[test]
    fn quincenas_se_ordenan_por_fecha() {
        let a = Quincena::nueva(2026, 11, MitadMes::Segunda).unwrap();
        let b = Quincena::nueva(2026, 12, MitadMes::Primera).unwrap();
        let c = Quincena::nueva(2026, 11, MitadMes::Primera).unwrap();
        assert!(c < a && a < b);
    }

    #[test]
    fn etiqueta_en_espanol() {
        assert_eq!(Quincena::nueva(2026, 11, MitadMes::Primera).unwrap().etiqueta(), "1–15 nov 2026");
        assert_eq!(Quincena::nueva(2026, 11, MitadMes::Segunda).unwrap().etiqueta(), "16–30 nov 2026");
    }

    #[test]
    fn rango_que_cruza_quincenas_se_parte_por_dias() {
        let primera = Quincena::nueva(2026, 11, MitadMes::Primera).unwrap();
        let segunda = Quincena::nueva(2026, 11, MitadMes::Segunda).unwrap();
        let (desde, hasta) = (fecha(2026, 11, 10), fecha(2026, 11, 20));
        assert_eq!(dias_de_rango_en_quincena(desde, hasta, primera), 6);
        assert_eq!(dias_de_rango_en_quincena(desde, hasta, segunda), 5);
    }

    #[test]
    fn rango_fuera_o_invertido_da_cero_dias() {
        let q = Quincena::nueva(2026, 11, MitadMes::Primera).unwrap();
        assert_eq!(dias_de_rango_en_quincena(fecha(2026, 11, 20), fecha(2026, 11, 25), q), 0);
        assert_eq!(dias_de_rango_en_quincena(fecha(2026, 11, 5), fecha(2026, 11, 3), q), 0);
    }

    #[test]
    fn rango_que_cubre_toda_la_quincena_cuenta_sus_dias_calendario() {
        let q = Quincena::nueva(2026, 12, MitadMes::Segunda).unwrap();
        assert_eq!(dias_de_rango_en_quincena(fecha(2026, 12, 16), fecha(2027, 1, 4), q), 16);
    }
}
