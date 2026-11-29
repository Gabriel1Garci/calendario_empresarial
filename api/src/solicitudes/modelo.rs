//! Patrón DTO vs modelo de base: `SolicitudFila` es la fila de la base (uso interno); `SolicitudPublica` y
//! `Disponibilidad` se envían al cliente; `NuevaSolicitud` es lo que se recibe y `DatosSolicitud` ya está validado.

use chrono::{NaiveDate, NaiveDateTime, NaiveTime};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use crate::saldo::reglas::AvisoSaldo;
use crate::solicitudes::reglas::{AvisoTotal, EstadoSolicitud, TipoSolicitud, UnidadCupo};

/// Fila de la tabla `solicitudes`.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct SolicitudFila {
    pub id: u64,
    pub solicitante_id: u64,
    pub departamento_id: u64,
    #[sqlx(try_from = "String")]
    pub tipo: TipoSolicitud,
    pub tipo_permiso_id: Option<u64>,
    pub fecha_inicio: NaiveDate,
    pub fecha_fin: NaiveDate,
    pub hora_inicio: Option<NaiveTime>,
    pub hora_fin: Option<NaiveTime>,
    pub comentario: Option<String>,
    #[sqlx(try_from = "String")]
    pub estado: EstadoSolicitud,
    pub con_goce: Option<bool>,
    pub motivo_rechazo: Option<String>,
    pub mensaje_devolucion: Option<String>,
    pub decidida_supervisor_por: Option<u64>,
    pub decidida_rrhh_por: Option<u64>,
    pub enviada_en: NaiveDateTime,
    pub creado_en: NaiveDateTime,
    pub actualizado_en: NaiveDateTime,
}

/// Lo que el cliente envía para pedir (POST) o reenviar (PUT) una solicitud.
#[derive(Debug, Clone, Deserialize)]
pub struct NuevaSolicitud {
    pub tipo: String,
    pub tipo_permiso_id: Option<u64>,
    pub fecha_inicio: NaiveDate,
    pub fecha_fin: Option<NaiveDate>,
    pub hora_inicio: Option<String>,
    pub hora_fin: Option<String>,
    pub comentario: Option<String>,
}

/// Solicitud ya validada y lista para guardarse, junto con las unidades de cupo que ocupa.
#[derive(Debug, Clone)]
pub struct DatosSolicitud {
    pub tipo: TipoSolicitud,
    pub tipo_permiso_id: Option<u64>,
    pub con_goce: Option<bool>,
    pub fecha_inicio: NaiveDate,
    pub fecha_fin: NaiveDate,
    pub hora_inicio: Option<NaiveTime>,
    pub hora_fin: Option<NaiveTime>,
    pub comentario: Option<String>,
    pub unidades: Vec<UnidadCupo>,
}

/// Persona resumida (id y nombre) para mostrar quién pide.
#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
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

/// Tipo de permiso resumido (id y nombre).
#[derive(Debug, Clone, Serialize)]
pub struct TipoPermisoResumen {
    pub id: u64,
    pub nombre: String,
}

/// Solicitud tal como la ve el cliente: horas como "HH:MM" y datos derivados (días de cupo y horas).
#[derive(Debug, Clone, Serialize)]
pub struct SolicitudPublica {
    pub id: u64,
    pub solicitante: PersonaResumen,
    pub departamento: DepartamentoResumen,
    pub tipo: TipoSolicitud,
    pub tipo_permiso: Option<TipoPermisoResumen>,
    pub fecha_inicio: NaiveDate,
    pub fecha_fin: NaiveDate,
    pub hora_inicio: Option<String>,
    pub hora_fin: Option<String>,
    pub comentario: Option<String>,
    pub estado: EstadoSolicitud,
    pub con_goce: Option<bool>,
    pub motivo_rechazo: Option<String>,
    pub mensaje_devolucion: Option<String>,
    /// Unidades de día que ocupa; en un permiso por horas es 0.
    pub dias_de_cupo: u32,
    /// Solo en permisos por horas.
    pub horas: Option<Decimal>,
    pub enviada_en: NaiveDateTime,
}

/// Rango de fechas de la consulta de disponibilidad (`?desde=&hasta=`).
#[derive(Debug, Deserialize)]
pub struct ConsultaDisponibilidad {
    pub desde: NaiveDate,
    pub hasta: NaiveDate,
}

/// Estado de un día para quien va a pedir: si se trabaja, si es feriado y si ya no tiene cupo.
#[derive(Debug, Clone, Serialize)]
pub struct DiaDisponible {
    pub fecha: NaiveDate,
    pub laborable: bool,
    pub feriado: bool,
    pub lleno: bool,
    pub hora_entrada: Option<String>,
    pub hora_salida: Option<String>,
}

/// Franja de 30 minutos que ya alcanzó el límite por hora.
#[derive(Debug, Clone, Serialize)]
pub struct FranjaLlena {
    pub fecha: NaiveDate,
    pub inicio: String,
}

/// Disponibilidad del departamento de quien consulta en un rango de fechas.
#[derive(Debug, Clone, Serialize)]
pub struct Disponibilidad {
    pub departamento_id: u64,
    pub limite_por_dia: u32,
    pub limite_por_hora: u32,
    pub dias: Vec<DiaDisponible>,
    pub franjas_llenas: Vec<FranjaLlena>,
}

/// Lo que se recibe al aprobar: `con_goce` solo cuenta en permisos; ausente, se conserva el que ya tenía.
#[derive(Debug, Clone, Deserialize)]
pub struct Aprobacion {
    pub con_goce: Option<bool>,
}

/// Lo que se recibe al rechazar: el motivo es obligatorio.
#[derive(Debug, Clone, Deserialize)]
pub struct Rechazo {
    pub motivo: String,
}

/// Solicitud en la bandeja de RRHH: con su posición de llegada y el aviso de ausencia total.
#[derive(Debug, Clone, Serialize)]
pub struct SolicitudEnBandeja {
    #[serde(flatten)]
    pub solicitud: SolicitudPublica,
    /// Posición en la bandeja (1, 2, 3…) por fecha de envío.
    pub orden_de_llegada: u32,
    pub aviso_total: Option<AvisoTotal>,
    /// Solo en vacaciones: cómo quedaría el saldo de la persona si se aprueba.
    pub aviso_saldo: Option<AvisoSaldo>,
}

/// Solicitud en la bandeja del supervisor: con el aviso de saldo (solo vacaciones).
#[derive(Debug, Clone, Serialize)]
pub struct SolicitudParaSupervisor {
    #[serde(flatten)]
    pub solicitud: SolicitudPublica,
    pub aviso_saldo: Option<AvisoSaldo>,
}

/// Cambio de estado de una solicitud junto con lo que se registra al decidir; lo que viene en `None` se conserva.
#[derive(Debug, Clone)]
pub struct CambioDeEstado {
    pub estado: EstadoSolicitud,
    pub decidida_supervisor_por: Option<u64>,
    pub decidida_rrhh_por: Option<u64>,
    pub con_goce: Option<bool>,
    pub motivo_rechazo: Option<String>,
    pub mensaje_devolucion: Option<String>,
}

impl CambioDeEstado {
    /// Cambio solo de estado, sin registrar nada más.
    pub fn a(estado: EstadoSolicitud) -> Self {
        Self {
            estado,
            decidida_supervisor_por: None,
            decidida_rrhh_por: None,
            con_goce: None,
            motivo_rechazo: None,
            mensaje_devolucion: None,
        }
    }
}
