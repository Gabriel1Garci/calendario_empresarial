//! Patrón DTO vs modelo de base: `FilaEvento` y `FilaPersona` son lo que lee el repositorio (uso interno);
//! `EventoAuditado`, `PaginaAuditoria` y `PersonaConRol` son lo que viaja al cliente.

use chrono::NaiveDateTime;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::roles::Rol;
use crate::solicitudes::modelo::PersonaResumen;

/// Parámetros de `GET /api/auditoria`; todos opcionales. `desde` y `hasta` son días de Panamá en `AAAA-MM-DD`.
#[derive(Debug, Default, Deserialize)]
pub struct ConsultaAuditoria {
    pub pagina: Option<u64>,
    pub por_pagina: Option<u64>,
    pub persona_id: Option<u64>,
    pub desde: Option<chrono::NaiveDate>,
    pub hasta: Option<chrono::NaiveDate>,
    pub tipo: Option<String>,
}

/// Evento tal como sale de la base, con el nombre y rol de quien lo hizo y el nombre de la persona representada.
#[derive(Debug, sqlx::FromRow)]
pub struct FilaEvento {
    pub id: u64,
    pub creado_en: NaiveDateTime,
    pub accion: String,
    pub entidad: String,
    pub entidad_id: Option<String>,
    pub ip: Option<String>,
    pub valor_anterior: Option<Value>,
    pub valor_nuevo: Option<Value>,
    pub actor_id: Option<u64>,
    pub actor_nombre: Option<String>,
    pub actor_rol: Option<String>,
    pub en_nombre_de_id: Option<u64>,
    pub en_nombre_de_nombre: Option<String>,
}

/// Persona con su rol: el actor de un evento y los elementos del filtro "Persona".
#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct PersonaConRol {
    pub id: u64,
    pub nombre_completo: String,
    #[sqlx(try_from = "String")]
    pub rol: Rol,
}

/// Evento que se envía al cliente.
#[derive(Debug, Serialize)]
pub struct EventoAuditado {
    pub id: u64,
    /// Instante en UTC, ISO 8601 con milisegundos y `Z`.
    pub fecha_hora: String,
    pub accion: String,
    pub accion_texto: String,
    pub categoria: &'static str,
    pub entidad: String,
    pub entidad_id: Option<String>,
    /// `None` cuando lo hizo el sistema o el correo no existe.
    pub actor: Option<PersonaConRol>,
    pub en_nombre_de: Option<PersonaResumen>,
    pub ip: Option<String>,
    pub valor_anterior: Option<Value>,
    pub valor_nuevo: Option<Value>,
}

/// Respuesta paginada de `GET /api/auditoria`.
#[derive(Debug, Serialize)]
pub struct PaginaAuditoria {
    pub eventos: Vec<EventoAuditado>,
    pub pagina: u64,
    pub por_pagina: u64,
    pub total: u64,
    pub total_paginas: u64,
}
