//! Validaciones de entrada compartidas por los servicios (funciones puras, sin acceso a la base).

use chrono::NaiveDate;

use crate::error::ErrorApi;

/// Valida un texto de 1 a `maximo` caracteres tras `trim` y lo devuelve ya recortado.
pub fn validar_texto(texto: &str, maximo: usize, codigo: &'static str, mensaje: &str) -> Result<String, ErrorApi> {
    let recortado = texto.trim();
    let largo = recortado.chars().count();
    if largo == 0 || largo > maximo {
        return Err(ErrorApi::Validacion { codigo, mensaje: mensaje.into() });
    }
    Ok(recortado.to_string())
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

    fn fecha(anio: i32, mes: u32, dia: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(anio, mes, dia).expect("fecha válida")
    }

    #[test]
    fn recorta_y_acepta_texto_dentro_del_largo() {
        assert_eq!(validar_texto("  hola ", 4, "c", "m").unwrap(), "hola");
    }

    #[test]
    fn rechaza_vacio_y_demasiado_largo() {
        assert!(validar_texto("   ", 4, "c", "m").is_err());
        assert!(validar_texto("hola!", 4, "c", "m").is_err());
    }

    #[test]
    fn fecha_de_ingreso_valida_e_invalida() {
        let hoy = fecha(2027, 6, 1);
        assert!(validar_fecha_ingreso(hoy, hoy).is_ok());
        assert!(validar_fecha_ingreso(fecha(1950, 1, 1), hoy).is_ok());
        assert!(validar_fecha_ingreso(fecha(2027, 6, 2), hoy).is_err());
        assert!(validar_fecha_ingreso(fecha(1949, 12, 31), hoy).is_err());
    }
}
