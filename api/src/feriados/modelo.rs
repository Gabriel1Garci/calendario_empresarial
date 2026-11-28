//! Patrón DTO vs modelo de base: `Feriado` es la fila (y lo que se envía al cliente); `DatosFeriado` es lo que se recibe.

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

/// Valor por defecto de `activo` cuando el cliente no lo envía.
fn verdadero() -> bool {
    true
}

/// Fila de la tabla `feriados`.
#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct Feriado {
    pub id: u64,
    pub fecha: NaiveDate,
    pub nombre: String,
    pub activo: bool,
    pub precargado: bool,
}

/// Datos para crear un feriado o reemplazar por completo uno existente.
#[derive(Debug, Deserialize)]
pub struct DatosFeriado {
    pub fecha: NaiveDate,
    pub nombre: String,
    #[serde(default = "verdadero")]
    pub activo: bool,
}
