//! Validación pura (sin base de datos) de los recargos de horas extra que edita RRHH.
//! Patrón: tabla de reglas (campo, rango) recorrida en un bucle, en vez de un `if` por cada campo.

use rust_decimal::Decimal;

use crate::error::ErrorApi;
use crate::horas_extra::ConfiguracionRecargos;

/// Máximo de decimales que admite cualquier valor de recargo o tope.
const MAXIMO_DECIMALES: u32 = 4;

/// Arma el error 400 `recargo_invalido` con el mensaje dado.
fn invalido(mensaje: String) -> ErrorApi {
    ErrorApi::Validacion { codigo: "recargo_invalido", mensaje }
}

/// Comprueba que el valor tenga a lo sumo 4 decimales (ignorando ceros finales).
fn validar_decimales(nombre: &str, valor: Decimal) -> Result<(), ErrorApi> {
    if valor.normalize().scale() > MAXIMO_DECIMALES {
        return Err(invalido(format!("{nombre} admite máximo {MAXIMO_DECIMALES} decimales.")));
    }
    Ok(())
}

/// Comprueba que el valor esté entre `minimo` y `maximo` (ambos incluidos).
fn validar_rango(nombre: &str, valor: Decimal, minimo: u32, maximo: u32) -> Result<(), ErrorApi> {
    if valor < Decimal::from(minimo) || valor > Decimal::from(maximo) {
        return Err(invalido(format!("{nombre} debe estar entre {minimo} y {maximo}.")));
    }
    Ok(())
}

/// Valida todos los valores de la configuración de recargos; el primero que no cumple da 400 `recargo_invalido`.
pub fn validar_configuracion_recargos(cfg: &ConfiguracionRecargos) -> Result<(), ErrorApi> {
    // (nombre legible, valor, mínimo, máximo)
    let rangos: [(&str, Decimal, u32, u32); 11] = [
        ("El factor de la jornada diurna en período diurno", cfg.diurna_periodo_diurno, 1, 5),
        ("El factor de la jornada diurna en período nocturno", cfg.diurna_periodo_nocturno, 1, 5),
        (
            "El factor de la jornada mixta iniciada de día en período diurno",
            cfg.mixta_iniciada_de_dia_periodo_diurno,
            1,
            5,
        ),
        (
            "El factor de la jornada mixta iniciada de día en período nocturno",
            cfg.mixta_iniciada_de_dia_periodo_nocturno,
            1,
            5,
        ),
        (
            "El factor de la jornada mixta iniciada de noche en período diurno",
            cfg.mixta_iniciada_de_noche_periodo_diurno,
            1,
            5,
        ),
        (
            "El factor de la jornada mixta iniciada de noche en período nocturno",
            cfg.mixta_iniciada_de_noche_periodo_nocturno,
            1,
            5,
        ),
        ("El factor de la jornada nocturna en período diurno", cfg.nocturna_periodo_diurno, 1, 5),
        ("El factor de la jornada nocturna en período nocturno", cfg.nocturna_periodo_nocturno, 1, 5),
        ("El factor de exceso del art. 36", cfg.factor_exceso_art36, 1, 5),
        ("El recargo de descanso o domingo", cfg.recargo_descanso_o_domingo, 0, 5),
        ("El recargo de feriado", cfg.recargo_feriado, 0, 5),
    ];
    for (nombre, valor, minimo, maximo) in rangos {
        validar_rango(nombre, valor, minimo, maximo)?;
        validar_decimales(nombre, valor)?;
    }

    let diario = cfg.tope_diario_horas;
    if diario <= Decimal::ZERO || diario > Decimal::from(24) {
        return Err(invalido("El tope diario de horas debe ser mayor que 0 y hasta 24.".into()));
    }
    validar_decimales("El tope diario de horas", diario)?;
    let semanal = cfg.tope_semanal_horas;
    if semanal < diario || semanal > Decimal::from(168) {
        return Err(invalido("El tope semanal de horas debe ser al menos el tope diario y hasta 168.".into()));
    }
    validar_decimales("El tope semanal de horas", semanal)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Texto del error de validación, para comparar mensajes.
    fn mensaje(resultado: Result<(), ErrorApi>) -> String {
        match resultado {
            Err(ErrorApi::Validacion { codigo: "recargo_invalido", mensaje }) => mensaje,
            otro => panic!("se esperaba recargo_invalido, llegó {otro:?}"),
        }
    }

    #[test]
    fn valores_de_fabrica_son_validos() {
        assert!(validar_configuracion_recargos(&ConfiguracionRecargos::default()).is_ok());
    }

    #[test]
    fn recargo_feriado_negativo_se_rechaza() {
        let cfg = ConfiguracionRecargos { recargo_feriado: Decimal::new(-1, 0), ..Default::default() };
        assert_eq!(
            mensaje(validar_configuracion_recargos(&cfg)),
            "El recargo de feriado debe estar entre 0 y 5."
        );
    }

    #[test]
    fn tope_semanal_menor_que_el_diario_se_rechaza() {
        let cfg = ConfiguracionRecargos {
            tope_diario_horas: Decimal::from(4),
            tope_semanal_horas: Decimal::from(3),
            ..Default::default()
        };
        assert!(mensaje(validar_configuracion_recargos(&cfg)).contains("tope semanal"));
    }

    #[test]
    fn factor_art33_menor_que_1_se_rechaza() {
        let cfg = ConfiguracionRecargos { diurna_periodo_diurno: Decimal::new(99, 2), ..Default::default() };
        assert!(mensaje(validar_configuracion_recargos(&cfg)).contains("debe estar entre 1 y 5"));
    }

    #[test]
    fn mas_de_cuatro_decimales_se_rechaza() {
        let cfg = ConfiguracionRecargos { recargo_feriado: Decimal::new(100001, 5), ..Default::default() };
        assert!(mensaje(validar_configuracion_recargos(&cfg)).contains("máximo 4 decimales"));
    }
}
