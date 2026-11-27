//! Patrón DTO vs modelo de base: `Usuario` es la fila completa de la base (incluye el hash, nunca sale de la API),
//! `UsuarioPublico` es lo que se envía al cliente `NuevoUsuario` es lo que se recibe para crear uno y `CambiosUsuario` para editarlo.

use chrono::{NaiveDate, NaiveDateTime};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use crate::roles::Rol;

/// Fila completa de la tabla `usuarios`. Es de uso interno: contiene `hash_contrasena`.
#[derive(Clone, Debug, sqlx::FromRow)]
pub struct Usuario {
    pub id: u64,
    pub nombre: String,
    pub apellido: String,
    pub cedula: String,
    pub correo: String,
    /// Se lee como texto y se convierte con `TryFrom<String>` (ver `roles.rs`).
    #[sqlx(try_from = "String")]
    pub rol: Rol,
    pub departamento_id: Option<u64>,
    pub fecha_ingreso: Option<NaiveDate>,
    pub salario_mensual: Option<Decimal>,
    pub hash_contrasena: String,
    pub debe_cambiar_contrasena: bool,
    pub intentos_fallidos: i32,
    pub bloqueado: bool,
    pub activo: bool,
    pub creado_en: NaiveDateTime,
    pub actualizado_en: NaiveDateTime,
}

/// Vista segura de un usuario para el cliente: no tiene el hash ni el contador de intentos.
#[derive(Debug, Serialize)]
pub struct UsuarioPublico {
    pub id: u64,
    pub nombre: String,
    pub apellido: String,
    pub cedula: String,
    pub correo: String,
    pub rol: Rol,
    pub departamento_id: Option<u64>,
    pub fecha_ingreso: Option<NaiveDate>,
    pub salario_mensual: Option<Decimal>,
    pub debe_cambiar_contrasena: bool,
    pub bloqueado: bool,
    pub activo: bool,
}

impl From<Usuario> for UsuarioPublico {
    /// Copia solo los campos que el cliente puede ver.
    fn from(usuario: Usuario) -> Self {
        UsuarioPublico {
            id: usuario.id,
            nombre: usuario.nombre,
            apellido: usuario.apellido,
            cedula: usuario.cedula,
            correo: usuario.correo,
            rol: usuario.rol,
            departamento_id: usuario.departamento_id,
            fecha_ingreso: usuario.fecha_ingreso,
            salario_mensual: usuario.salario_mensual,
            debe_cambiar_contrasena: usuario.debe_cambiar_contrasena,
            bloqueado: usuario.bloqueado,
            activo: usuario.activo,
        }
    }
}

/// Datos para crear un usuario (también es el cuerpo JSON que recibe el administrador).
#[derive(Deserialize)]
pub struct NuevoUsuario {
    pub nombre: String,
    pub apellido: String,
    pub cedula: String,
    pub correo: String,
    pub rol: Rol,
    pub departamento_id: Option<u64>,
    pub fecha_ingreso: Option<NaiveDate>,
    pub salario_mensual: Option<Decimal>,
    pub contrasena_inicial: String,
}

/// Cambios para editar un usuario: solo se modifican los campos presentes (`Some`).
#[derive(Deserialize)]
pub struct CambiosUsuario {
    pub nombre: Option<String>,
    pub apellido: Option<String>,
    pub cedula: Option<String>,
    pub correo: Option<String>,
    pub rol: Option<Rol>,
    pub departamento_id: Option<u64>,
    pub fecha_ingreso: Option<NaiveDate>,
    pub salario_mensual: Option<Decimal>,
}

/// Cuerpo de `POST /api/usuarios/{id}/contrasena-temporal`.
#[derive(Deserialize)]
pub struct SolicitudContrasenaTemporal {
    pub contrasena_temporal: String,
}

/// Deja el correo en su forma canónica (sin espacios y en minúsculas) para que "Ana@X.com " y "ana@x.com"
/// sean la misma persona. Se usa al guardar y al iniciar sesión.
pub fn normalizar_correo(correo: &str) -> String {
    correo.trim().to_lowercase()
}
