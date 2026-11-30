//! Patrón DTO vs modelo de base: `IncidenciaFila` es la fila de la base (con los nombres ya unidos), `Incidencia` se
//! envía al cliente, `NuevaIncidencia` es lo que se recibe y `DatosIncidencia` ya está validado y listo para guardarse.

use chrono::{NaiveDate, NaiveDateTime, NaiveTime};
use serde::{Deserialize, Serialize};

use crate::incidencias::reglas::{Decision, EstadoIncidencia, TipoIncidencia};

/// Lo que el cliente envía para registrar una incidencia; `persona_id` y `decision` solo los acepta RRHH.
#[derive(Debug, Clone, Deserialize)]
pub struct NuevaIncidencia {
    pub tipo: TipoIncidencia,
    pub fecha_inicio: NaiveDate,
    pub fecha_fin: Option<NaiveDate>,
    pub hora_llegada: Option<String>,
    pub motivo_id: Option<u64>,
    pub motivo_otro: Option<String>,
    pub comentario: Option<String>,
    pub persona_id: Option<u64>,
    pub decision: Option<Decision>,
}

/// Cuerpo de `POST /api/incidencias/{id}/decidir`.
#[derive(Debug, Clone, Deserialize)]
pub struct DecisionDeRrhh {
    pub decision: Decision,
}

/// Incidencia ya validada, lista para guardarse junto con los días que cubre.
#[derive(Debug, Clone)]
pub struct DatosIncidencia {
    pub persona_id: u64,
    pub departamento_id: u64,
    pub tipo: TipoIncidencia,
    pub fecha_inicio: NaiveDate,
    pub fecha_fin: NaiveDate,
    pub hora_inicio: Option<NaiveTime>,
    pub hora_llegada: Option<NaiveTime>,
    pub minutos: Option<u32>,
    pub motivo_id: Option<u64>,
    pub motivo_otro: Option<String>,
    pub comentario: Option<String>,
    pub estado: EstadoIncidencia,
    pub registrada_por: u64,
    pub decidida_por: Option<u64>,
    pub dias: Vec<NaiveDate>,
}

/// Fila de `incidencias` con los nombres de la persona, el departamento, el motivo y quien la registró.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct IncidenciaFila {
    pub id: u64,
    pub persona_id: u64,
    pub persona_nombre: String,
    pub departamento_id: u64,
    pub departamento_nombre: String,
    #[sqlx(try_from = "String")]
    pub tipo: TipoIncidencia,
    pub fecha_inicio: NaiveDate,
    pub fecha_fin: NaiveDate,
    pub hora_llegada: Option<NaiveTime>,
    pub minutos: Option<u16>,
    pub motivo: Option<String>,
    pub comentario: Option<String>,
    #[sqlx(try_from = "String")]
    pub estado: EstadoIncidencia,
    pub registrada_por_id: u64,
    pub registrada_por_nombre: String,
    pub creado_en: NaiveDateTime,
}

/// Lo mínimo de una incidencia bloqueada para decidirla.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct IncidenciaBloqueada {
    pub persona_id: u64,
    #[sqlx(try_from = "String")]
    pub estado: EstadoIncidencia,
}

/// Una incidencia en un día de la persona, con lo necesario para saber si choca con una solicitud.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct IncidenciaDelDia {
    pub fecha: NaiveDate,
    #[sqlx(try_from = "String")]
    pub tipo: TipoIncidencia,
    pub hora_inicio: Option<NaiveTime>,
    pub hora_llegada: Option<NaiveTime>,
}

/// Persona resumida (id y nombre).
#[derive(Debug, Clone, Serialize)]
pub struct PersonaResumen {
    pub id: u64,
    pub nombre_completo: String,
}

/// Departamento resumido (id y nombre).
#[derive(Debug, Clone, Serialize)]
pub struct DepartamentoResumen {
    pub id: u64,
    pub nombre: String,
}

/// Incidencia tal como la ve el cliente: días como lista de fechas y la hora de llegada como "HH:MM".
#[derive(Debug, Clone, Serialize)]
pub struct Incidencia {
    pub id: u64,
    pub tipo: TipoIncidencia,
    pub persona: PersonaResumen,
    pub departamento: DepartamentoResumen,
    pub fecha_inicio: NaiveDate,
    pub fecha_fin: NaiveDate,
    pub dias: Vec<NaiveDate>,
    pub hora_llegada: Option<String>,
    pub minutos: Option<u16>,
    pub motivo: Option<String>,
    pub comentario: Option<String>,
    pub estado: EstadoIncidencia,
    pub registrada_por: PersonaResumen,
    pub creada_en: NaiveDateTime,
}
