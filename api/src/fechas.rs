//! Fechas de Panamá: zona horaria fija UTC−5 (sin horario de verano) y el "hoy" local.
//! Patrón Utilidad: funciones sin estado que el resto del sistema reutiliza.

use chrono::{FixedOffset, NaiveDate, Utc};

/// Zona horaria de Panamá: UTC−5 todo el año.
pub fn zona_panama() -> FixedOffset {
    FixedOffset::west_opt(5 * 3600).expect("UTC-5 es un desfase válido")
}

/// Fecha de hoy según el reloj de Panamá.
pub fn hoy_en_panama() -> NaiveDate {
    Utc::now().with_timezone(&zona_panama()).date_naive()
}
