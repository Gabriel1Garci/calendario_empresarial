//! Patrón DTO vs modelo de base: `SolicitudAprobada` es la fila que lee el repositorio (uso interno); `Calendario` y
//! sus partes son lo que se envía al cliente, ya sin los datos que quien consulta no puede ver.

use chrono::{NaiveDate, NaiveDateTime, NaiveTime};
use serde::{Deserialize, Serialize};

use crate::calendario::reglas::TipoEvento;
use crate::solicitudes::modelo::{DepartamentoResumen, PersonaResumen, TipoPermisoResumen};
use crate::solicitudes::reglas::TipoSolicitud;

/// Rango de fechas de la consulta (`?desde=&hasta=`) y, para RRHH y Gerencia, el departamento a filtrar.
#[derive(Debug, Deserialize)]
pub struct ConsultaCalendario {
    pub desde: NaiveDate,
    pub hasta: NaiveDate,
    pub departamento_id: Option<u64>,
}

/// Solicitud aprobada con los nombres que el calendario necesita (persona, departamento y tipo de permiso).
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct SolicitudAprobada {
    pub id: u64,
    pub solicitante_id: u64,
    pub solicitante_nombre: String,
    pub departamento_id: u64,
    pub departamento_nombre: String,
    /// Supervisor asignado al departamento de la solicitud (uso interno, no viaja en la respuesta).
    pub supervisor_id: Option<u64>,
    #[sqlx(try_from = "String")]
    pub tipo: TipoSolicitud,
    pub fecha_inicio: NaiveDate,
    pub fecha_fin: NaiveDate,
    pub hora_inicio: Option<NaiveTime>,
    pub hora_fin: Option<NaiveTime>,
    pub tipo_permiso_id: Option<u64>,
    pub tipo_permiso_nombre: Option<String>,
}

/// Feriado activo dentro de la ventana.
#[derive(Debug, Clone, Serialize)]
pub struct FeriadoDelCalendario {
    pub fecha: NaiveDate,
    pub nombre: String,
}

/// Estado de un día del departamento que se mira: si se trabaja y si ya no tiene cupo.
#[derive(Debug, Clone, Serialize)]
pub struct DiaDelCalendario {
    pub fecha: NaiveDate,
    pub laborable: bool,
    pub lleno: bool,
}

/// Una persona fuera de la oficina, con las fechas que ocupa dentro de la ventana.
#[derive(Debug, Clone, Serialize)]
pub struct EventoDelCalendario {
    pub tipo: TipoEvento,
    pub persona: PersonaResumen,
    pub departamento: DepartamentoResumen,
    pub fechas: Vec<NaiveDate>,
    pub hora_inicio: Option<String>,
    pub hora_fin: Option<String>,
    /// Solo lo ven la propia persona, su supervisor y RRHH; para el resto es `null`.
    pub tipo_permiso: Option<TipoPermisoResumen>,
    /// Motivo de una ausencia o tardanza; misma regla de privacidad que `tipo_permiso`, para el resto es `null`.
    pub motivo: Option<String>,
    pub es_mio: bool,
}

/// Respuesta del calendario: `departamento` es `null` y `dias` está vacío al ver toda la empresa.
#[derive(Debug, Clone, Serialize)]
pub struct Calendario {
    pub departamento: Option<DepartamentoResumen>,
    pub feriados: Vec<FeriadoDelCalendario>,
    pub dias: Vec<DiaDelCalendario>,
    pub eventos: Vec<EventoDelCalendario>,
}

/// Ausencia o tardanza ya decidida por RRHH (justificada o injustificada), con los nombres que el calendario necesita.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct IncidenciaDecidida {
    pub id: u64,
    pub persona_id: u64,
    pub persona_nombre: String,
    pub departamento_id: u64,
    pub departamento_nombre: String,
    /// Supervisor asignado al departamento del registro (uso interno, no viaja en la respuesta).
    pub supervisor_id: Option<u64>,
    /// `ausencia` o `tardanza`, tal como se guarda.
    pub tipo: String,
    pub fecha_inicio: NaiveDate,
    pub hora_inicio: Option<NaiveTime>,
    pub hora_llegada: Option<NaiveTime>,
    /// Motivo del catálogo o el texto de "Otro" (uso interno: solo viaja a quien puede verlo).
    pub motivo: Option<String>,
}

/// Horas extra confirmadas, con inicio y fin en hora local de Panamá (las fechas que ocupan salen de sus tramos).
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct HorasExtraConfirmadas {
    pub id: u64,
    pub persona_id: u64,
    pub persona_nombre: String,
    pub departamento_id: u64,
    pub departamento_nombre: String,
    /// Supervisor asignado al departamento del registro (uso interno, no viaja en la respuesta).
    pub supervisor_id: Option<u64>,
    pub inicio: NaiveDateTime,
    pub fin: NaiveDateTime,
}
