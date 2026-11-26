//! Patrón Configuración desde el entorno: todos los ajustes salen de variables de entorno (nunca del código).

use anyhow::Context;

/// Ajustes de la API leídos al arrancar.
pub struct Config {
    pub url_base_datos: String,
    pub puerto: u16,
    pub admin_inicial_correo: Option<String>,
    pub admin_inicial_contrasena: Option<String>,
    pub cookie_segura: bool,
}

impl Config {
    /// Lee la configuración de las variables de entorno; falla si falta `DATABASE_URL`.
    pub fn desde_entorno() -> anyhow::Result<Config> {
        let url_base_datos = std::env::var("DATABASE_URL").context("falta la variable DATABASE_URL")?;
        let puerto = match std::env::var("PUERTO_API") {
            Ok(texto) => texto.parse::<u16>().context("PUERTO_API debe ser un número de puerto válido")?,
            Err(_) => 8000,
        };
        Ok(Config {
            url_base_datos,
            puerto,
            admin_inicial_correo: variable_opcional("ADMIN_INICIAL_CORREO"),
            admin_inicial_contrasena: variable_opcional("ADMIN_INICIAL_CONTRASENA"),
            // Por seguridad es true salvo que se diga explícitamente "false" (pruebas locales por http).
            cookie_segura: std::env::var("COOKIE_SEGURA").map(|v| v != "false").unwrap_or(true),
        })
    }
}

/// Devuelve el valor de una variable, o `None` si no existe o está vacía.
fn variable_opcional(nombre: &str) -> Option<String> {
    std::env::var(nombre).ok().filter(|valor| !valor.is_empty())
}
