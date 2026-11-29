//! Patrón DTO vs modelo de base: `Usuario` es la fila completa de la base (incluye el hash, nunca sale de la API),
//! `UsuarioPublico` es lo que se envía al cliente `NuevoUsuario` es lo que se recibe para crear uno y `CambiosUsuario` para editarlo.

use chrono::{NaiveDate, NaiveDateTime};
use rust_decimal::Decimal;
use serde::{Deserialize, Deserializer, Serialize};

use crate::roles::Rol;

/// Quién hace una acción de gestión (patrón Objeto de parámetros): viaja junto hasta el servicio y la auditoría.
pub struct Actor {
    pub id: u64,
    pub rol: Rol,
    pub ip: Option<String>,
}

/// Fila completa de la tabla `usuarios`. Es de uso interno: contiene `hash_contrasena`.
/// `Debug` es manual para que el hash nunca llegue a un log por accidente (por ejemplo con `{:?}`).
#[derive(Clone, sqlx::FromRow)]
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

impl std::fmt::Debug for Usuario {
    /// Igual que el `Debug` derivado, pero con `hash_contrasena` reemplazado por `"[oculto]"`.
    fn fmt(&self, formato: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formato
            .debug_struct("Usuario")
            .field("id", &self.id)
            .field("nombre", &self.nombre)
            .field("apellido", &self.apellido)
            .field("cedula", &self.cedula)
            .field("correo", &self.correo)
            .field("rol", &self.rol)
            .field("departamento_id", &self.departamento_id)
            .field("fecha_ingreso", &self.fecha_ingreso)
            .field("salario_mensual", &self.salario_mensual)
            .field("hash_contrasena", &"[oculto]")
            .field("debe_cambiar_contrasena", &self.debe_cambiar_contrasena)
            .field("intentos_fallidos", &self.intentos_fallidos)
            .field("bloqueado", &self.bloqueado)
            .field("activo", &self.activo)
            .field("creado_en", &self.creado_en)
            .field("actualizado_en", &self.actualizado_en)
            .finish()
    }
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

/// Distingue "campo ausente" de "campo en null": ausente = `None` (no cambia), `null` = `Some(None)` (se vacía),
/// valor = `Some(Some(valor))`. Sin esto serde convertiría ambos casos en `None`.
fn doble_opcion<'de, D, T>(deserializador: D) -> Result<Option<Option<T>>, D::Error>
where
    T: Deserialize<'de>,
    D: Deserializer<'de>,
{
    Option::<T>::deserialize(deserializador).map(Some)
}

/// Cambios para editar un usuario: solo se modifican los campos presentes (`Some`).
/// `departamento_id` admite además `null` para dejar al usuario sin departamento.
#[derive(Deserialize)]
pub struct CambiosUsuario {
    pub nombre: Option<String>,
    pub apellido: Option<String>,
    pub cedula: Option<String>,
    pub correo: Option<String>,
    pub rol: Option<Rol>,
    #[serde(default, deserialize_with = "doble_opcion")]
    pub departamento_id: Option<Option<u64>>,
    pub fecha_ingreso: Option<NaiveDate>,
    pub salario_mensual: Option<Decimal>,
}

/// Cuerpo de `POST /api/usuarios/{id}/contrasena-temporal`.
#[derive(Deserialize)]
pub struct SolicitudContrasenaTemporal {
    pub contrasena_temporal: String,
}

/// Parámetros de paginación de `GET /api/usuarios?pagina=1&por_pagina=20`.
#[derive(Debug, Default, Deserialize)]
pub struct ConsultaPaginada {
    pub pagina: Option<u64>,
    pub por_pagina: Option<u64>,
}

/// Respuesta paginada de `GET /api/usuarios`.
#[derive(Debug, Serialize)]
pub struct PaginaUsuarios {
    pub usuarios: Vec<UsuarioPublico>,
    pub pagina: u64,
    pub por_pagina: u64,
    pub total: u64,
    pub total_paginas: u64,
}

/// Deja el correo en su forma canónica (sin espacios y en minúsculas) para que "Ana@X.com " y "ana@x.com"
/// sean la misma persona. Se usa al guardar y al iniciar sesión.
pub fn normalizar_correo(correo: &str) -> String {
    correo.trim().to_lowercase()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// El `Debug` de `Usuario` no debe mostrar el hash de la contraseña.
    #[test]
    fn debug_de_usuario_oculta_el_hash() {
        let momento = NaiveDate::from_ymd_opt(2026, 1, 1).unwrap().and_hms_opt(0, 0, 0).unwrap();
        let usuario = Usuario {
            id: 1,
            nombre: "Ana".into(),
            apellido: "Prueba".into(),
            cedula: "1".into(),
            correo: "ana@x.com".into(),
            rol: Rol::Colaborador,
            departamento_id: None,
            fecha_ingreso: None,
            salario_mensual: None,
            hash_contrasena: "$argon2id$secreto".into(),
            debe_cambiar_contrasena: false,
            intentos_fallidos: 0,
            bloqueado: false,
            activo: true,
            creado_en: momento,
            actualizado_en: momento,
        };
        let texto = format!("{usuario:?}");
        assert!(!texto.contains("argon2id"), "{texto}");
        assert!(texto.contains("[oculto]"));
    }
}
