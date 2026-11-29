//! Patrón DTO vs modelo de base: `Departamento` y `HorarioBaseFila` son filas de la base (uso interno);
//! `DepartamentoPublico` y `HorarioBasePublico` se envían al cliente; las demás estructuras son lo que se recibe.

use chrono::{NaiveDate, NaiveDateTime, NaiveTime};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

/// Fila de la tabla `departamentos`.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Departamento {
    pub id: u64,
    pub nombre: String,
    pub supervisor_id: Option<u64>,
    pub limite_por_dia: u32,
    pub limite_por_hora: u32,
    pub creado_en: NaiveDateTime,
    pub actualizado_en: NaiveDateTime,
}

/// Fila de la tabla `horarios_base`: el horario que rige desde `vigente_desde`.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct HorarioBaseFila {
    pub departamento_id: u64,
    pub vigente_desde: NaiveDate,
    /// Códigos separados por comas, por ejemplo "lun,mar,mie".
    pub dias_laborables: String,
    pub hora_entrada: NaiveTime,
    pub hora_salida: NaiveTime,
    pub almuerzo_minutos: u16,
}

/// Horario base tal como lo ve el cliente: horas como "HH:MM" y datos derivados (tipo de jornada y horas efectivas).
#[derive(Debug, Clone, Serialize)]
pub struct HorarioBasePublico {
    pub dias_laborables: Vec<String>,
    pub hora_entrada: String,
    pub hora_salida: String,
    pub almuerzo_minutos: u32,
    pub tipo_jornada: String,
    pub horas_efectivas: Decimal,
    pub vigente_desde: NaiveDate,
}

/// Persona que supervisa un departamento (o candidata a hacerlo).
#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct SupervisorResumen {
    pub id: u64,
    pub nombre_completo: String,
}

/// Departamento completo para el cliente.
#[derive(Debug, Clone, Serialize)]
pub struct DepartamentoPublico {
    pub id: u64,
    pub nombre: String,
    pub supervisor: Option<SupervisorResumen>,
    pub limite_por_dia: u32,
    pub limite_por_hora: u32,
    pub horario: HorarioBasePublico,
    /// Usuarios activos del departamento, sin contar al Admin.
    pub cantidad_personas: u64,
}

/// Datos para crear un departamento.
#[derive(Debug, Deserialize)]
pub struct NuevoDepartamento {
    pub nombre: String,
}

/// Reemplazo completo del nombre y del supervisor; `supervisor_id: null` deja el departamento sin supervisor.
#[derive(Debug, Deserialize)]
pub struct CambiosDepartamento {
    pub nombre: String,
    pub supervisor_id: Option<u64>,
}

/// Nuevos cupos de ausencia simultánea.
#[derive(Debug, Deserialize)]
pub struct NuevosLimites {
    pub limite_por_dia: u32,
    pub limite_por_hora: u32,
}

/// Nuevo horario base, que rige desde hoy (hora de Panamá).
#[derive(Debug, Deserialize)]
pub struct NuevoHorario {
    pub dias_laborables: Vec<String>,
    pub hora_entrada: String,
    pub hora_salida: String,
    pub almuerzo_minutos: u32,
}
