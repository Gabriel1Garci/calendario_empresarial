//! Validaciones de entrada compartidas por los servicios (funciones puras, sin acceso a la base).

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

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn recorta_y_acepta_texto_dentro_del_largo() {
        assert_eq!(validar_texto("  hola ", 4, "c", "m").unwrap(), "hola");
    }

    #[test]
    fn rechaza_vacio_y_demasiado_largo() {
        assert!(validar_texto("   ", 4, "c", "m").is_err());
        assert!(validar_texto("hola!", 4, "c", "m").is_err());
    }
}
