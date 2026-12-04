//! XIII mes (décimo tercer mes) en tres partidas anuales, calculado sobre lo devengado en 8 quincenas.
//! Patrón Objeto de Valor (`Partida`) más cálculo puro, sin base de datos ni HTTP.

use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde_json::{json, Value};

use super::calculo::{redondear_monto, ClaseLinea, LineaRecibo, ReciboCalculado, TipoLinea};
use super::configuracion::ConfiguracionPlanilla;
use super::quincena::Quincena;
use crate::error::ErrorApi;

/// Una partida del XIII mes: 1 (16-dic a 15-abr), 2 (16-abr a 15-ago) o 3 (16-ago a 15-dic); se paga al final del período.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Partida {
    pub anio: i32,
    pub numero: u8,
}

impl Partida {
    /// Crea una partida validando que el número sea 1, 2 o 3 y el año esté entre 1901 y 9999.
    pub fn nueva(anio: i32, numero: u8) -> Result<Self, ErrorApi> {
        if !(1..=3).contains(&numero) || !(1901..=9999).contains(&anio) {
            return Err(ErrorApi::Validacion {
                codigo: "partida_invalida",
                mensaje: format!("La partida {numero} del año {anio} no es válida."),
            });
        }
        Ok(Partida { anio, numero })
    }

    fn fecha(anio: i32, mes: u32, dia: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(anio, mes, dia).expect("partida validada")
    }

    /// Primer día que cubre la partida.
    pub fn inicio(&self) -> NaiveDate {
        match self.numero {
            1 => Self::fecha(self.anio - 1, 12, 16),
            2 => Self::fecha(self.anio, 4, 16),
            _ => Self::fecha(self.anio, 8, 16),
        }
    }

    /// Último día que cubre la partida (también el día de pago).
    pub fn fin(&self) -> NaiveDate {
        match self.numero {
            1 => Self::fecha(self.anio, 4, 15),
            2 => Self::fecha(self.anio, 8, 15),
            _ => Self::fecha(self.anio, 12, 15),
        }
    }

    /// Las 8 quincenas que cubre la partida, en orden.
    pub fn quincenas(&self) -> Vec<Quincena> {
        let mut quincenas = vec![Quincena::de_fecha(self.inicio())];
        while quincenas.len() < 8 {
            let siguiente = quincenas.last().expect("hay al menos una").siguiente();
            quincenas.push(siguiente);
        }
        quincenas
    }

    /// Etiqueta para el recibo, por ejemplo "XIII mes – 3.ª partida 2026".
    pub fn etiqueta(&self) -> String {
        format!("XIII mes – {}.ª partida {}", self.numero, self.anio)
    }
}

/// Lo devengado en una quincena de la partida; `estimado` marca las quincenas aún sin planilla cerrada.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DevengadoQuincena {
    pub quincena: Quincena,
    pub monto: Decimal,
    pub estimado: bool,
}

/// Porcentaje (fracción, 0.0725 = 7.25 %) de un monto, redondeado a 2 decimales.
fn porcentaje_de(monto: Decimal, porcentaje: Decimal) -> Decimal {
    redondear_monto(monto * porcentaje)
}

/// Un monto con exactamente 2 decimales (`3520.00`, `0.00`), para que el texto que sale por la API sea estable.
fn con_dos_decimales(monto: Decimal) -> Decimal {
    let mut redondeado = redondear_monto(monto);
    redondeado.rescale(2);
    redondeado
}

/// Calcula el XIII mes de una partida: total devengado / 12, con CSS, Seguro Educativo e ISR a los porcentajes `_decimo`.
pub fn calcular_decimo(partida: Partida, devengados: &[DevengadoQuincena], cfg: &ConfiguracionPlanilla) -> ReciboCalculado {
    let total_devengado: Decimal = devengados.iter().map(|devengado| devengado.monto).sum();
    let monto = redondear_monto(total_devengado / Decimal::from(12)).max(Decimal::ZERO);
    let detalle: Vec<Value> = devengados
        .iter()
        .map(|d| json!({ "quincena": d.quincena.etiqueta(), "monto": con_dos_decimales(d.monto), "estimado": d.estimado }))
        .collect();
    let mut lineas = vec![LineaRecibo {
        concepto: partida.etiqueta(),
        tipo: TipoLinea::Ingreso,
        clase: ClaseLinea::Decimo,
        cantidad: Some(con_dos_decimales(total_devengado)),
        monto,
        detalle: Some(Value::Array(detalle)),
    }];
    let css = porcentaje_de(monto, cfg.porcentaje_css_decimo);
    let seguro_educativo = porcentaje_de(monto, cfg.porcentaje_seguro_educativo_decimo);
    let isr = porcentaje_de(monto, cfg.porcentaje_isr_decimo);
    for (concepto, clase, valor) in [
        ("CSS", ClaseLinea::Css, css),
        ("Seguro Educativo", ClaseLinea::SeguroEducativo, seguro_educativo),
        ("ISR", ClaseLinea::Isr, isr),
    ] {
        if !valor.is_zero() {
            lineas.push(LineaRecibo {
                concepto: concepto.into(),
                tipo: TipoLinea::Deduccion,
                clase,
                cantidad: None,
                monto: valor,
                detalle: None,
            });
        }
    }
    ReciboCalculado {
        quincena: Quincena::de_fecha(partida.fin()),
        lineas,
        total_ingresos: monto,
        total_descuentos: Decimal::ZERO,
        base_gravable: monto,
        css,
        seguro_educativo,
        isr,
        neto: monto - css - seguro_educativo - isr,
        valor_dia: Decimal::ZERO,
        valor_hora: Decimal::ZERO,
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::str::FromStr;

    fn d(texto: &str) -> Decimal {
        Decimal::from_str(texto).unwrap()
    }

    fn fecha(anio: i32, mes: u32, dia: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(anio, mes, dia).unwrap()
    }

    #[test]
    fn partida_periodos_y_quincenas() {
        let primera = Partida::nueva(2027, 1).unwrap();
        assert_eq!((primera.inicio(), primera.fin()), (fecha(2026, 12, 16), fecha(2027, 4, 15)));
        let quincenas = primera.quincenas();
        assert_eq!(quincenas.len(), 8);
        assert_eq!(quincenas[0].inicio(), fecha(2026, 12, 16));
        assert_eq!(quincenas[7].fin(), fecha(2027, 4, 15));
        let tercera = Partida::nueva(2026, 3).unwrap();
        assert_eq!((tercera.inicio(), tercera.fin()), (fecha(2026, 8, 16), fecha(2026, 12, 15)));
        let segunda = Partida::nueva(2026, 2).unwrap();
        assert_eq!((segunda.inicio(), segunda.fin()), (fecha(2026, 4, 16), fecha(2026, 8, 15)));
        for partida in [primera, segunda, tercera] {
            let quincenas = partida.quincenas();
            assert_eq!(quincenas.first().unwrap().inicio(), partida.inicio());
            assert_eq!(quincenas.last().unwrap().fin(), partida.fin());
        }
        assert_eq!(tercera.etiqueta(), "XIII mes – 3.ª partida 2026");
    }

    #[test]
    fn partida_invalida() {
        for numero in [0, 4] {
            match Partida::nueva(2026, numero) {
                Err(ErrorApi::Validacion { codigo, .. }) => assert_eq!(codigo, "partida_invalida"),
                otro => panic!("se esperaba partida_invalida, llegó {otro:?}"),
            }
        }
    }

    fn ocho_quincenas(estimadas: usize) -> Vec<DevengadoQuincena> {
        Partida::nueva(2026, 3)
            .unwrap()
            .quincenas()
            .into_iter()
            .enumerate()
            .map(|(i, quincena)| DevengadoQuincena { quincena, monto: d("440"), estimado: i >= 8 - estimadas })
            .collect()
    }

    #[test]
    fn decimo_de_ocho_quincenas() {
        let recibo = calcular_decimo(Partida::nueva(2026, 3).unwrap(), &ocho_quincenas(0), &ConfiguracionPlanilla::default());
        let linea = &recibo.lineas[0];
        assert_eq!(linea.clase, ClaseLinea::Decimo);
        assert_eq!(linea.cantidad, Some(d("3520")));
        assert_eq!(linea.monto, d("293.33"));
        assert_eq!(linea.detalle.as_ref().unwrap().as_array().unwrap().len(), 8);
        assert_eq!(recibo.css, d("21.27"));
        assert_eq!(recibo.seguro_educativo, d("0"));
        assert_eq!(recibo.isr, d("0"));
        assert_eq!(recibo.neto, d("272.06"));
        assert_eq!(recibo.lineas.len(), 2);
    }

    #[test]
    fn decimo_negativo_se_topa_en_cero() {
        let negativo = vec![DevengadoQuincena {
            quincena: Partida::nueva(2026, 3).unwrap().quincenas()[0],
            monto: d("-100"),
            estimado: false,
        }];
        let recibo = calcular_decimo(Partida::nueva(2026, 3).unwrap(), &negativo, &ConfiguracionPlanilla::default());
        assert_eq!((recibo.total_ingresos, recibo.css, recibo.neto), (d("0"), d("0"), d("0")));
    }

    #[test]
    fn decimo_marca_estimadas() {
        let recibo = calcular_decimo(Partida::nueva(2026, 3).unwrap(), &ocho_quincenas(2), &ConfiguracionPlanilla::default());
        let detalle = recibo.lineas[0].detalle.as_ref().unwrap();
        assert_eq!(detalle[5]["estimado"], false);
        assert_eq!(detalle[6]["estimado"], true);
        assert_eq!(detalle[7]["estimado"], true);
        assert_eq!(detalle[0]["quincena"], "16–31 ago 2026");
    }
}
