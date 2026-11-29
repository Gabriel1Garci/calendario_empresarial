//! Patrón DTO vs modelo de base: las `*Fila` son filas de la base (uso interno); `SaldoPublico`, `AjustePublico`,
//! `EmpleadoPublico` y `DetalleEmpleado` se envían al cliente; `NuevoAjuste`, `DatosLaborales` y `ConsultaEmpleados`
//! es lo que se recibe.

use chrono::{NaiveDate, NaiveDateTime};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use crate::roles::Rol;
use crate::saldo::reglas::{a_dias_enteros, redondear, Saldo};

/// Saldo tal como lo ve el cliente: decimales como texto, redondeados a 2 decimales.
#[derive(Debug, Clone, Serialize)]
pub struct SaldoPublico {
    pub acumulados: Decimal,
    pub tomados: Decimal,
    pub en_tramite: Decimal,
    pub ajustes: Decimal,
    pub disponibles: Decimal,
    pub disponibles_enteros: i64,
}

impl From<&Saldo> for SaldoPublico {
    /// Redondea cada cifra y agrega los disponibles en días enteros (hacia abajo).
    fn from(saldo: &Saldo) -> Self {
        SaldoPublico {
            acumulados: redondear(saldo.acumulados),
            tomados: redondear(saldo.tomados),
            en_tramite: redondear(saldo.en_tramite),
            ajustes: redondear(saldo.ajustes),
            disponibles: redondear(saldo.disponibles),
            disponibles_enteros: a_dias_enteros(saldo.disponibles),
        }
    }
}

/// Fila de `ajustes_saldo` con el nombre de quien lo registró.
#[derive(Debug, sqlx::FromRow)]
pub struct AjusteFila {
    pub id: u64,
    pub dias: Decimal,
    pub motivo: String,
    pub registrado_por: String,
    pub creado_en: NaiveDateTime,
}

/// Ajuste manual tal como lo ve el cliente.
#[derive(Debug, Clone, Serialize)]
pub struct AjustePublico {
    pub id: u64,
    pub dias: Decimal,
    pub motivo: String,
    pub registrado_por: String,
    pub creado_en: NaiveDateTime,
}

impl From<AjusteFila> for AjustePublico {
    /// Copia la fila redondeando los días.
    fn from(fila: AjusteFila) -> Self {
        AjustePublico {
            id: fila.id,
            dias: redondear(fila.dias),
            motivo: fila.motivo,
            registrado_por: fila.registrado_por,
            creado_en: fila.creado_en,
        }
    }
}

/// Respuesta de `GET /api/saldo/mio`.
#[derive(Debug, Serialize)]
pub struct DetalleSaldo {
    pub fecha_ingreso: Option<NaiveDate>,
    pub saldo: SaldoPublico,
    pub ajustes: Vec<AjustePublico>,
}

/// Datos de saldo de una persona leídos de la base (insumo de `calcular_saldo`).
#[derive(Debug, Clone)]
pub struct DatosDeSaldo {
    pub fecha_ingreso: Option<NaiveDate>,
    pub tomados: Decimal,
    pub en_tramite: Decimal,
    pub ajustes: Decimal,
}

/// Fila de un empleado (persona activa que pide días) con el nombre de su departamento.
#[derive(Debug, sqlx::FromRow)]
pub struct EmpleadoFila {
    pub id: u64,
    pub nombre_completo: String,
    pub cedula: String,
    #[sqlx(try_from = "String")]
    pub rol: Rol,
    pub departamento_id: Option<u64>,
    pub departamento_nombre: Option<String>,
    pub fecha_ingreso: Option<NaiveDate>,
    pub salario_mensual: Option<Decimal>,
}

/// Departamento resumido (id y nombre).
#[derive(Debug, Clone, Serialize)]
pub struct DepartamentoDeEmpleado {
    pub id: u64,
    pub nombre: String,
}

/// Empleado con su saldo, tal como lo ve RRHH.
#[derive(Debug, Clone, Serialize)]
pub struct EmpleadoPublico {
    pub id: u64,
    pub nombre_completo: String,
    pub cedula: String,
    pub rol: Rol,
    pub departamento: Option<DepartamentoDeEmpleado>,
    pub fecha_ingreso: Option<NaiveDate>,
    pub salario_mensual: Option<Decimal>,
    pub saldo: SaldoPublico,
}

/// Un empleado con su historial de ajustes (incluye todo lo de `DetalleSaldo`).
#[derive(Debug, Serialize)]
pub struct DetalleEmpleado {
    #[serde(flatten)]
    pub empleado: EmpleadoPublico,
    pub ajustes: Vec<AjustePublico>,
}

/// Respuesta paginada de `GET /api/empleados`.
#[derive(Debug, Serialize)]
pub struct PaginaEmpleados {
    pub empleados: Vec<EmpleadoPublico>,
    pub pagina: u64,
    pub por_pagina: u64,
    pub total: u64,
    pub total_paginas: u64,
}

/// Parámetros de `GET /api/empleados?pagina=&por_pagina=&buscar=`.
#[derive(Debug, Default, Deserialize)]
pub struct ConsultaEmpleados {
    pub pagina: Option<u64>,
    pub por_pagina: Option<u64>,
    pub buscar: Option<String>,
}

/// Cuerpo de `POST /api/empleados/{id}/ajustes`.
#[derive(Debug, Deserialize)]
pub struct NuevoAjuste {
    pub dias: Decimal,
    pub motivo: String,
}

/// Cuerpo de `PUT /api/empleados/{id}/datos-laborales`: solo se cambia lo presente.
#[derive(Debug, Deserialize)]
pub struct DatosLaborales {
    pub fecha_ingreso: Option<NaiveDate>,
    pub salario_mensual: Option<Decimal>,
}
