//! Patrón DTO vs modelo de base: las `Fila...` son lo que lee el repositorio (uso interno); `PanelGerencia` y sus
//! partes son lo que viaja al cliente, con los decimales ya como texto de 2 decimales.

use chrono::{NaiveDate, NaiveDateTime};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use crate::solicitudes::modelo::{DepartamentoResumen, PersonaResumen};

/// Parámetros de consulta del panel: período (año y mes, juntos) y departamento, todos opcionales.
#[derive(Debug, Deserialize)]
pub struct ConsultaPanel {
    pub anio: Option<i32>,
    pub mes: Option<u32>,
    pub departamento_id: Option<u64>,
}

/// Período que mueve el ranking y las horas extra.
#[derive(Debug, Serialize)]
pub struct Periodo {
    pub anio: i32,
    pub mes: u32,
    pub desde: NaiveDate,
    pub hasta: NaiveDate,
}

/// Quién está fuera hoy en un departamento, sin tipo de permiso ni motivo.
#[derive(Debug, Serialize)]
pub struct FueraHoyDeDepartamento {
    pub departamento: DepartamentoResumen,
    pub vacaciones: Vec<PersonaResumen>,
    pub permisos: Vec<PersonaResumen>,
    pub ausencias: Vec<PersonaResumen>,
}

/// Fila del ranking tal como la agrega la base: conteos enteros por persona (las franjas son de 30 minutos).
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaRanking {
    pub persona_id: u64,
    pub nombre_completo: String,
    pub departamento_id: Option<u64>,
    pub departamento_nombre: Option<String>,
    pub ausencias_justificadas: i64,
    pub ausencias_injustificadas: i64,
    pub tardanzas: i64,
    pub minutos_tardanza: i64,
    pub dias_permiso: i64,
    pub franjas_permiso: i64,
}

/// Línea del ranking que se envía al cliente.
#[derive(Debug, Serialize)]
pub struct LineaDeRanking {
    pub persona: PersonaResumen,
    pub departamento: Option<DepartamentoResumen>,
    pub ausencias_justificadas: i64,
    pub ausencias_injustificadas: i64,
    pub tardanzas: i64,
    pub minutos_tardanza: i64,
    pub dias_permiso: String,
    pub horas_permiso: String,
}

/// Horas extra pagadas de un grupo de recibos cerrados (el departamento es el texto copiado al cerrar).
#[derive(Debug, sqlx::FromRow)]
pub struct FilaHorasExtra {
    pub departamento: Option<String>,
    pub horas: Decimal,
    pub monto: Decimal,
}

/// Horas extra pagadas por departamento que se envían al cliente.
#[derive(Debug, Serialize)]
pub struct HorasExtraDeDepartamento {
    pub departamento: String,
    pub horas: String,
    pub monto_pagado: String,
}

/// Persona activa que puede tener saldo de vacaciones, con su departamento actual.
#[derive(Debug, sqlx::FromRow)]
pub struct FilaPersonaConSaldo {
    pub id: u64,
    pub nombre_completo: String,
    pub departamento_id: Option<u64>,
    pub departamento_nombre: Option<String>,
}

/// Persona con su saldo disponible (en días, texto de 2 decimales).
#[derive(Debug, Serialize)]
pub struct SaldoDePersona {
    pub persona: PersonaResumen,
    pub departamento: Option<DepartamentoResumen>,
    pub disponibles: String,
}

/// Saldos que Gerencia vigila: muy altos y negativos.
#[derive(Debug, Serialize)]
pub struct SaldosVigilados {
    pub mas_de_30: Vec<SaldoDePersona>,
    pub negativos: Vec<SaldoDePersona>,
}

/// Solicitud pendiente de decisión, con los nombres que el panel muestra.
#[derive(Debug, sqlx::FromRow)]
pub struct FilaPendiente {
    pub id: u64,
    pub persona_id: u64,
    pub persona_nombre: String,
    pub departamento_id: u64,
    pub departamento_nombre: String,
    pub tipo: String,
    pub estado: String,
    pub enviada_en: NaiveDateTime,
}

/// Solicitud que lleva más de 48 horas esperando.
#[derive(Debug, Serialize)]
pub struct SolicitudAntigua {
    pub id: u64,
    pub persona: PersonaResumen,
    pub departamento: DepartamentoResumen,
    pub tipo: String,
    pub estado: String,
    /// Momento del envío en UTC con `Z`.
    pub enviada_en: String,
    pub dias_esperando: i64,
}

/// Solicitudes pendientes: el total, cuántas pasan de 48 horas y esas mismas, la más vieja primero.
#[derive(Debug, Serialize)]
pub struct Pendientes {
    pub total: usize,
    pub mas_de_2_dias: usize,
    pub antiguas: Vec<SolicitudAntigua>,
}

/// Respuesta completa del panel de Gerencia.
#[derive(Debug, Serialize)]
pub struct PanelGerencia {
    pub periodo: Periodo,
    pub hoy: NaiveDate,
    pub departamentos: Vec<DepartamentoResumen>,
    pub fuera_hoy: Vec<FueraHoyDeDepartamento>,
    pub ranking: Vec<LineaDeRanking>,
    pub horas_extra: Vec<HorasExtraDeDepartamento>,
    pub saldos: SaldosVigilados,
    pub pendientes: Pendientes,
}
