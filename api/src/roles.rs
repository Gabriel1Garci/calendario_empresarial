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
