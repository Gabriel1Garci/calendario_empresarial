//! Patrón DTO vs modelo de base: las `*Fila` se leen de la base (uso interno), las demás estructuras se reciben o se
//! envían al cliente, y `NuevoRecibo` es lo que el servicio entrega al repositorio para guardar un recibo ya calculado.

use chrono::{NaiveDate, NaiveDateTime};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

use super::calculo::{ClaseLinea, LineaRecibo};
use super::quincena::{MitadMes, Quincena};
use crate::error::ErrorApi;
use crate::incidencias::modelo::PersonaResumen;

/// Cuerpo de `POST /api/planillas/quincenas`.
#[derive(Debug, Clone, Deserialize)]
pub struct SolicitudQuincena {
    pub anio: i32,
    pub mes: u32,
    pub mitad: MitadMes,
}

/// Cuerpo de `POST /api/planillas/decimo`; la partida se valida al generar (así un 7 da `partida_invalida`).
#[derive(Debug, Clone, Deserialize)]
pub struct SolicitudDecimo {
    pub anio: i32,
    pub partida: i32,
}

/// Cuerpo de `POST /api/planillas/{id}/bonos`.
#[derive(Debug, Clone, Deserialize)]
pub struct DatosBono {
    pub persona_id: u64,
    pub concepto: String,
    pub monto: Decimal,
}

/// Cuerpo de `PUT /api/planillas/{id}/bonos/{bono_id}`.
#[derive(Debug, Clone, Deserialize)]
pub struct CambiosBono {
    pub concepto: String,
    pub monto: Decimal,
}

/// Parámetros de `GET /api/planillas`.
#[derive(Debug, Clone, Deserialize)]
pub struct ConsultaPlanillas {
    pub tipo: Option<String>,
}

/// Persona que puede entrar a una planilla, con el nombre de su departamento actual.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct PersonaPlanilla {
    pub id: u64,
    pub nombre_completo: String,
    pub cedula: String,
    pub departamento_id: Option<u64>,
    pub departamento_nombre: Option<String>,
    pub fecha_ingreso: Option<NaiveDate>,
    pub salario_mensual: Option<Decimal>,
}

/// Tipo de registro de donde sale una línea (`origenes_linea.tipo_registro`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TipoRegistro {
    Solicitud,
    Incidencia,
    TramoHorasExtra,
}

impl TipoRegistro {
    /// Código guardado en la base.
    pub fn codigo(self) -> &'static str {
        match self {
            TipoRegistro::Solicitud => "solicitud",
            TipoRegistro::Incidencia => "incidencia",
            TipoRegistro::TramoHorasExtra => "tramo_horas_extra",
        }
    }

    /// Tipo que corresponde a un código guardado; un código desconocido es un error interno (dato dañado).
    pub fn desde_codigo(codigo: &str) -> Result<Self, ErrorApi> {
        match codigo {
            "solicitud" => Ok(TipoRegistro::Solicitud),
            "incidencia" => Ok(TipoRegistro::Incidencia),
            "tramo_horas_extra" => Ok(TipoRegistro::TramoHorasExtra),
            otro => Err(ErrorApi::Interno(anyhow::anyhow!("tipo de registro desconocido en origenes_linea: {otro}"))),
        }
    }
}

/// Un registro (o un día o tramo de él) que originó una línea del recibo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Origen {
    pub tipo_registro: TipoRegistro,
    pub registro_id: u64,
    pub fecha: NaiveDate,
    pub con_efecto: bool,
}

/// Código de una clase de línea (el mismo texto que usa serde), para guardarlo y agrupar los conceptos.
pub fn codigo_de_clase(clase: ClaseLinea) -> Result<String, ErrorApi> {
    match serde_json::to_value(clase) {
        Ok(Value::String(codigo)) => Ok(codigo),
        otro => Err(ErrorApi::Interno(anyhow::anyhow!("la clase {clase:?} no se serializa como texto: {otro:?}"))),
    }
}

/// Línea ya calculada con los registros que la originaron, lista para guardarse.
#[derive(Debug, Clone)]
pub struct NuevaLinea {
    pub linea: LineaRecibo,
    pub origenes: Vec<Origen>,
    /// En un ajuste: etiqueta de la quincena original ("1–15 oct 2026").
    pub quincena_origen: Option<String>,
}

/// Totales de un recibo (todos en cero para quien no se pudo calcular).
#[derive(Debug, Clone, Default)]
pub struct TotalesRecibo {
    pub total_ingresos: Decimal,
    pub total_descuentos: Decimal,
    pub base_gravable: Decimal,
    pub css: Decimal,
    pub seguro_educativo: Decimal,
    pub isr: Decimal,
    pub neto: Decimal,
}

/// Recibo ya calculado de una persona, listo para guardarse con sus líneas.
#[derive(Debug, Clone)]
pub struct NuevoRecibo {
    pub persona: PersonaPlanilla,
    pub tipo_jornada: Option<String>,
    pub dias_pagables: Decimal,
    pub totales: TotalesRecibo,
    pub lineas: Vec<NuevaLinea>,
    pub advertencias: Vec<String>,
}

/// Fila de `planillas`; la configuración se lee como texto.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct PlanillaFila {
    pub id: u64,
    pub tipo: String,
    pub anio: i16,
    pub mes: Option<u8>,
    pub mitad: Option<String>,
    pub partida: Option<u8>,
    pub inicio: NaiveDate,
    pub fin: NaiveDate,
    pub estado: String,
    pub configuracion: Option<String>,
}

impl PlanillaFila {
    /// Etiqueta para mostrar: la de la quincena ("1–15 oct 2026") o la partida del XIII mes.
    pub fn etiqueta(&self) -> String {
        match (self.tipo.as_str(), self.mes, self.mitad.as_deref()) {
            ("quincena", Some(mes), Some(mitad)) => {
                let mitad = if mitad == "primera" { MitadMes::Primera } else { MitadMes::Segunda };
                Quincena::nueva(i32::from(self.anio), u32::from(mes), mitad)
                    .map_or_else(|_| self.inicio.to_string(), |q| q.etiqueta())
            }
            _ => format!("XIII mes – {}.ª partida {}", self.partida.unwrap_or(0), self.anio),
        }
    }
}

/// Fila de `recibos`; las advertencias se leen como texto JSON.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct ReciboFila {
    pub id: u64,
    pub persona_id: u64,
    pub nombre_completo: String,
    pub cedula: String,
    pub departamento: Option<String>,
    pub fecha_ingreso: Option<NaiveDate>,
    pub salario_mensual: Option<Decimal>,
    pub tipo_jornada: Option<String>,
    pub dias_pagables: Decimal,
    pub total_ingresos: Decimal,
    pub total_descuentos: Decimal,
    pub base_gravable: Decimal,
    pub css: Decimal,
    pub seguro_educativo: Decimal,
    pub isr: Decimal,
    pub neto: Decimal,
    pub saldo_vacaciones: Option<Decimal>,
    pub advertencias: String,
}

/// Recibo cerrado de una persona con lo que muestra la lista de Mis recibos, ya unido a su planilla (sin
/// configuración: la lista no la usa).
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct ReciboPropioFila {
    pub recibo_id: u64,
    pub neto: Decimal,
    pub cerrada_en: NaiveDateTime,
    #[sqlx(flatten)]
    pub planilla: PlanillaFila,
}

/// Una fila de `GET /api/recibos/mios`.
#[derive(Debug, Clone, Serialize)]
pub struct ReciboDeLista {
    pub id: u64,
    pub planilla: PlanillaResumen,
    pub neto: Decimal,
    pub cerrada_en: NaiveDateTime,
}

/// Fila de `lineas_recibo`; el detalle se lee como texto JSON.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct LineaFila {
    pub id: u64,
    pub recibo_id: u64,
    pub clase: String,
    pub tipo: String,
    pub concepto: String,
    pub cantidad: Option<Decimal>,
    pub monto: Decimal,
    pub quincena_origen: Option<String>,
    pub detalle: Option<String>,
}

/// Fila de `origenes_linea`.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct OrigenFila {
    pub linea_id: u64,
    pub tipo_registro: String,
    pub registro_id: u64,
    pub fecha: NaiveDate,
    pub con_efecto: bool,
}

/// Fila de `bonos`.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct BonoFila {
    pub id: u64,
    pub persona_id: u64,
    pub concepto: String,
    pub monto: Decimal,
}

/// Planilla en las listas y en el recibo.
#[derive(Debug, Clone, Serialize)]
pub struct PlanillaResumen {
    pub id: u64,
    pub tipo: String,
    pub etiqueta: String,
    pub inicio: NaiveDate,
    pub fin: NaiveDate,
    pub estado: String,
}

/// Totales de la planilla completa.
#[derive(Debug, Clone, Serialize)]
pub struct TotalesPlanilla {
    pub ingresos: Decimal,
    pub descuentos: Decimal,
    pub deducciones: Decimal,
    pub neto: Decimal,
}

/// Cosas que RRHH debe revisar antes de cerrar.
#[derive(Debug, Clone, Serialize)]
pub struct AvisosPlanilla {
    pub sin_salario: Vec<PersonaResumen>,
    pub sin_departamento: Vec<PersonaResumen>,
    pub neto_negativo: Vec<PersonaResumen>,
    pub quincenas_sin_cerrar: Vec<String>,
}

/// Persona de un recibo.
#[derive(Debug, Clone, Serialize)]
pub struct PersonaDeRecibo {
    pub id: u64,
    pub nombre_completo: String,
    pub cedula: String,
}

/// Una fila de la tabla de la planilla.
#[derive(Debug, Clone, Serialize)]
pub struct ReciboResumen {
    pub persona: PersonaDeRecibo,
    pub departamento: Option<String>,
    pub salario_mensual: Option<Decimal>,
    pub dias_pagables: Decimal,
    /// Monto por clase de línea (`salario_ordinario`, `horas_extra`, `css`, ...).
    pub conceptos: BTreeMap<String, Decimal>,
    pub total_ingresos: Decimal,
    pub total_descuentos: Decimal,
    /// Suma de CSS, Seguro Educativo e ISR.
    pub deducciones: Decimal,
    pub neto: Decimal,
    pub advertencias: Vec<String>,
}

/// Planilla con sus totales, avisos y una fila por persona.
#[derive(Debug, Clone, Serialize)]
pub struct PlanillaDetalle {
    pub id: u64,
    pub tipo: String,
    pub etiqueta: String,
    pub inicio: NaiveDate,
    pub fin: NaiveDate,
    pub estado: String,
    pub totales: TotalesPlanilla,
    pub avisos: AvisosPlanilla,
    pub recibos: Vec<ReciboResumen>,
}

/// Empresa que paga (nombre y RUC de la configuración).
#[derive(Debug, Clone, Serialize)]
pub struct EmpresaRecibo {
    pub nombre: String,
    pub ruc: String,
}

/// Datos de la persona que se copian en el recibo.
#[derive(Debug, Clone, Serialize)]
pub struct PersonaCopiada {
    pub nombre_completo: String,
    pub cedula: String,
    pub departamento: Option<String>,
    pub fecha_ingreso: Option<NaiveDate>,
}

/// Los registros que originaron una línea: cuántos y cuáles.
#[derive(Debug, Clone, Serialize)]
pub struct OrigenesPublicos {
    pub cantidad_registros: usize,
    pub registros: Vec<Origen>,
}

/// Línea del recibo tal como la ve el cliente.
#[derive(Debug, Clone, Serialize)]
pub struct LineaPublica {
    pub clase: String,
    pub tipo: String,
    pub concepto: String,
    pub cantidad: Option<Decimal>,
    pub monto: Decimal,
    pub quincena_origen: Option<String>,
    pub detalle: Option<Value>,
    pub origenes: OrigenesPublicos,
}

/// Bono de la persona en la planilla.
#[derive(Debug, Clone, Serialize)]
pub struct BonoPublico {
    pub id: u64,
    pub concepto: String,
    pub monto: Decimal,
}

/// Recibo completo de una persona en una planilla.
#[derive(Debug, Clone, Serialize)]
pub struct Recibo {
    pub planilla: PlanillaResumen,
    pub empresa: EmpresaRecibo,
    pub persona: PersonaCopiada,
    pub salario_mensual: Option<Decimal>,
    pub tipo_jornada: Option<String>,
    pub dias_pagables: Decimal,
    pub lineas: Vec<LineaPublica>,
    pub bonos: Vec<BonoPublico>,
    pub total_ingresos: Decimal,
    pub total_descuentos: Decimal,
    pub base_gravable: Decimal,
    pub css: Decimal,
    pub seguro_educativo: Decimal,
    pub isr: Decimal,
    pub neto: Decimal,
    pub saldo_vacaciones: Option<Decimal>,
    pub advertencias: Vec<String>,
}
