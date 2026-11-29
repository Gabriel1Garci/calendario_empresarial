//! Patrón DTO vs modelo de base: `HorasExtraFila` es la fila de la base (con los nombres ya unidos), `HorasExtra` se
//! envía al cliente, `NuevasHorasExtra` es lo que se recibe y `DatosHorasExtra` ya está validado y listo para guardarse.

use chrono::{NaiveDate, NaiveDateTime};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use super::reglas::EstadoHorasExtra;
use crate::incidencias::modelo::{DepartamentoResumen, PersonaResumen};

/// Lo que el cliente envía para registrar horas extra: momentos locales "AAAA-MM-DDTHH:MM" (se aceptan segundos).
#[derive(Debug, Clone, Deserialize)]
pub struct NuevasHorasExtra {
    pub inicio: String,
    pub fin: String,
    pub comentario: Option<String>,
}

/// Cuerpo de `POST /api/horas-extra/{id}/rechazar`; sin motivo (o en blanco) se responde 400.
#[derive(Debug, Clone, Deserialize)]
pub struct Rechazo {
    pub motivo: Option<String>,
}

/// Registro ya validado, listo para guardarse.
#[derive(Debug, Clone)]
pub struct DatosHorasExtra {
    pub persona_id: u64,
    pub departamento_id: u64,
    pub inicio: NaiveDateTime,
    pub fin: NaiveDateTime,
    pub comentario: Option<String>,
    pub estado: EstadoHorasExtra,
}

/// Fila de `horas_extra` con los nombres de la persona y del departamento y el salario actual de la persona.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct HorasExtraFila {
    pub id: u64,
    pub persona_id: u64,
    pub persona_nombre: String,
    pub salario_mensual: Option<Decimal>,
    pub departamento_id: u64,
    pub departamento_nombre: String,
    pub inicio: NaiveDateTime,
    pub fin: NaiveDateTime,
    pub comentario: Option<String>,
    #[sqlx(try_from = "String")]
    pub estado: EstadoHorasExtra,
    pub motivo_rechazo: Option<String>,
    pub creado_en: NaiveDateTime,
}

/// Lo mínimo de un registro bloqueado `FOR UPDATE` para decidirlo.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct HorasExtraBloqueada {
    pub persona_id: u64,
    pub departamento_id: u64,
    pub inicio: NaiveDateTime,
    pub fin: NaiveDateTime,
    #[sqlx(try_from = "String")]
    pub estado: EstadoHorasExtra,
}

/// Fila de `tramos_horas_extra`: el tramo congelado al confirmar. Período y tipo de día se leen como texto.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct TramoFila {
    pub horas_extra_id: u64,
    pub fecha: NaiveDate,
    pub inicio: NaiveDateTime,
    pub fin: NaiveDateTime,
    pub horas: Decimal,
    pub periodo: String,
    pub tipo_dia: String,
    pub factor_art33: Decimal,
    pub recargo_dia: Decimal,
    pub excede_tope: bool,
    pub factor_total: Decimal,
}

/// Tramo tal como lo ve el cliente: códigos en minúscula y decimales normalizados (como texto en el JSON).
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct TramoPublico {
    pub fecha: NaiveDate,
    pub inicio: NaiveDateTime,
    pub fin: NaiveDateTime,
    pub horas: Decimal,
    pub periodo: &'static str,
    pub tipo_dia: &'static str,
    pub factor_art33: Decimal,
    pub recargo_dia: Decimal,
    pub excede_tope: bool,
    pub factor_total: Decimal,
    /// `None` si la persona no tiene salario.
    pub monto: Option<Decimal>,
}

/// Desglose por tramos con sus totales y advertencias.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct DesglosePublico {
    pub tramos: Vec<TramoPublico>,
    pub total_horas: Decimal,
    pub total_monto: Option<Decimal>,
    pub advertencias: Vec<String>,
}

/// Registro de horas extra tal como lo ve el cliente; una rechazada lleva `desglose: null`.
#[derive(Debug, Clone, Serialize)]
pub struct HorasExtra {
    pub id: u64,
    pub persona: PersonaResumen,
    pub departamento: DepartamentoResumen,
    pub inicio: NaiveDateTime,
    pub fin: NaiveDateTime,
    pub comentario: Option<String>,
    pub estado: EstadoHorasExtra,
    pub motivo_rechazo: Option<String>,
    pub desglose: Option<DesglosePublico>,
    pub registrada_en: NaiveDateTime,
}
