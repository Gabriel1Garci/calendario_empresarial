//! Patrón Configuración desde el entorno: todos los ajustes salen de variables de entorno (nunca del código).

use anyhow::Context;

/// Ajustes de la API leídos al arrancar.
pub struct Config {
    pub url_base_datos: String,
    pub puerto: u16,
    pub admin_inicial_correo: Option<String>,
    pub admin_inicial_contrasena: Option<String>,
    pub cookie_segura: bool,
    /// Intentos de login permitidos por minuto y por IP.
    pub limite_login_por_minuto: u32,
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
            limite_login_por_minuto: leer_limite_login(std::env::var("LIMITE_LOGIN_POR_MINUTO").ok().as_deref())?,
        })
    }
}

/// Devuelve el valor de una variable, o `None` si no existe o está vacía.
fn variable_opcional(nombre: &str) -> Option<String> {
    std::env::var(nombre).ok().filter(|valor| !valor.is_empty())
}

/// Interpreta `LIMITE_LOGIN_POR_MINUTO`: 10 si no está definida o está vacía; error si no es un entero positivo.
/// Es configurable porque las pruebas de punta a punta hacen muchos logins desde una sola IP.
fn leer_limite_login(texto: Option<&str>) -> anyhow::Result<u32> {
    match texto.filter(|valor| !valor.is_empty()) {
        None => Ok(10),
        Some(valor) => match valor.parse::<u32>() {
            Ok(limite) if limite > 0 => Ok(limite),
            _ => anyhow::bail!("LIMITE_LOGIN_POR_MINUTO debe ser un entero mayor que cero"),
        },
    }
}

#[cfg(test)]
mod pruebas {
    use super::leer_limite_login;

    #[test]
    fn el_limite_de_login_tiene_valor_por_defecto_y_valida() {
        assert_eq!(leer_limite_login(None).unwrap(), 10);
        assert_eq!(leer_limite_login(Some("")).unwrap(), 10);
        assert_eq!(leer_limite_login(Some("200")).unwrap(), 200);
        assert!(leer_limite_login(Some("0")).is_err());
        assert!(leer_limite_login(Some("mucho")).is_err());
    }
}
