//! Patrón DTO vs modelo de base: `TipoPermiso` y `MotivoIncidencia` son filas (y lo que se envía al cliente);
//! `DatosTipoPermiso` y `DatosMotivo` son lo que se recibe, siempre como reemplazo completo.

use serde::{Deserialize, Serialize};

/// Valor por defecto de `activo` cuando el cliente no lo envía.
fn verdadero() -> bool {
    true
}

/// Fila de la tabla `tipos_permiso`.
#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct TipoPermiso {
    pub id: u64,
    pub nombre: String,
    pub con_goce_por_defecto: bool,
    pub activo: bool,
}

/// Datos para crear un tipo de permiso o reemplazar uno existente.
#[derive(Debug, Deserialize)]
pub struct DatosTipoPermiso {
    pub nombre: String,
    pub con_goce_por_defecto: bool,
    #[serde(default = "verdadero")]
    pub activo: bool,
}

/// Fila de la tabla `motivos_incidencia`.
#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct MotivoIncidencia {
    pub id: u64,
    pub nombre: String,
    pub activo: bool,
}

/// Datos para crear un motivo de incidencia o reemplazar uno existente.
#[derive(Debug, Deserialize)]
pub struct DatosMotivo {
    pub nombre: String,
    #[serde(default = "verdadero")]
    pub activo: bool,
}

/// Lo único que se publica de la empresa sin sesión: el nombre que se muestra en la barra de la web.
#[derive(Debug, Clone, Serialize)]
pub struct DatosEmpresa {
    pub nombre: String,
}
