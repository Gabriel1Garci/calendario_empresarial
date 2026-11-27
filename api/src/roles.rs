//! Enum de dominio (tipo seguro): los cinco roles posibles de un usuario, para que no existan roles inválidos en el código.

use serde::{Deserialize, Serialize};

/// Rol de un usuario; coincide con el `ENUM` de la columna `usuarios.rol`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(rename_all = "snake_case")]
pub enum Rol {
    Colaborador,
    Supervisor,
    Rrhh,
    Gerencia,
    Admin,
}

impl TryFrom<String> for Rol {
    type Error = String;

    /// Convierte el texto de la columna `rol`. Hace falta porque sqlx no reconoce el tipo ENUM de MariaDB
    /// al leer una fila completa hacia el enum; se lee como texto y se convierte aquí.
    fn try_from(texto: String) -> Result<Self, Self::Error> {
        match texto.as_str() {
            "colaborador" => Ok(Rol::Colaborador),
            "supervisor" => Ok(Rol::Supervisor),
            "rrhh" => Ok(Rol::Rrhh),
            "gerencia" => Ok(Rol::Gerencia),
            "admin" => Ok(Rol::Admin),
            otro => Err(format!("rol desconocido: {otro}")),
        }
    }
}
