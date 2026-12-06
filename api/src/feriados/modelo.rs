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
    pub recurrente: bool,
}

/// Datos para crear feriados (uno o un rango de días).
#[derive(Debug, Deserialize)]
pub struct DatosFeriado {
    pub fecha: NaiveDate,
    /// Solo al crear: último día del rango (se crea un feriado por día); sin él, un solo día.
    #[serde(default)]
    pub fecha_fin: Option<NaiveDate>,
    pub nombre: String,
    #[serde(default = "verdadero")]
    pub activo: bool,
    #[serde(default)]
    pub recurrente: bool,
}

/// Datos para reemplazar por completo un feriado existente: `recurrente` es obligatorio para no cambiarlo sin querer.
#[derive(Debug, Deserialize)]
pub struct DatosEdicionFeriado {
    pub fecha: NaiveDate,
    pub nombre: String,
    #[serde(default = "verdadero")]
    pub activo: bool,
    pub recurrente: bool,
}
