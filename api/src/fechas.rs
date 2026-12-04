//! Fechas de Panamá: zona horaria fija UTC−5 (sin horario de verano) y el "hoy" local.
//! Patrón Utilidad: funciones sin estado que el resto del sistema reutiliza.

use chrono::{FixedOffset, NaiveDate, NaiveDateTime, Timelike, Utc};

/// Zona horaria de Panamá: UTC−5 todo el año.
pub fn zona_panama() -> FixedOffset {
    FixedOffset::west_opt(5 * 3600).expect("UTC-5 es un desfase válido")
}

/// Fecha de hoy según el reloj de Panamá.
pub fn hoy_en_panama() -> NaiveDate {
    Utc::now().with_timezone(&zona_panama()).date_naive()
}

/// Fecha y hora actuales según el reloj de Panamá, sin segundos.
pub fn ahora_en_panama() -> NaiveDateTime {
    let ahora = Utc::now().with_timezone(&zona_panama()).naive_local();
    ahora.with_second(0).and_then(|hora| hora.with_nanosecond(0)).unwrap_or(ahora)
}
