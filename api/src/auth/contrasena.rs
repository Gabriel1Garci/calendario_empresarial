//! Funciones puras (patrón Fachada sobre Argon2): ocultan el detalle del algoritmo de hash
//! y la política de contraseñas detrás de tres funciones simples, sin tocar la base de datos.

use argon2::password_hash::rand_core::OsRng;
use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::Argon2;

use crate::error::ErrorApi;

/// Largo mínimo de una contraseña, contado en caracteres (no en bytes).
const LARGO_MINIMO: usize = 10;

/// Genera el hash Argon2id en formato PHC con una sal aleatoria.
/// Se guarda el hash y nunca la contraseña, para que una fuga de la base no exponga claves.
pub fn hashear(contrasena: &str) -> Result<String, ErrorApi> {
    let sal = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(contrasena.as_bytes(), &sal)
        .map(|hash| hash.to_string())
        .map_err(|error| ErrorApi::Interno(anyhow::anyhow!("no se pudo hashear la contraseña: {error}")))
}

/// Comprueba una contraseña contra un hash guardado; devuelve `false` si no coincide
/// o si el hash está mal formado (así el login no distingue ambos casos).
pub fn verificar(contrasena: &str, hash: &str) -> bool {
    match PasswordHash::new(hash) {
        Ok(hash_analizado) => Argon2::default()
            .verify_password(contrasena.as_bytes(), &hash_analizado)
            .is_ok(),
        Err(_) => false,
    }
}

/// Exige el largo mínimo; se cuentan caracteres para no penalizar letras como la «ñ».
pub fn validar_politica(contrasena: &str) -> Result<(), ErrorApi> {
    if contrasena.chars().count() < LARGO_MINIMO {
        return Err(ErrorApi::Validacion {
            codigo: "contrasena_debil",
            mensaje: "La contraseña debe tener al menos 10 caracteres.".into(),
        });
    }
    Ok(())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn hash_y_verificacion() {
        let h = hashear("clave-segura-123").unwrap();
        assert!(h.starts_with("$argon2id$"));
        assert!(verificar("clave-segura-123", &h));
        assert!(!verificar("otra-clave-123", &h));
        assert!(!verificar("clave-segura-123", "no-es-un-hash"));
    }

    #[test]
    fn politica_rechaza_con_codigo_y_mensaje_exactos() {
        match validar_politica("123456789") {
            Err(ErrorApi::Validacion { codigo, mensaje }) => {
                assert_eq!(codigo, "contrasena_debil");
                assert_eq!(mensaje, "La contraseña debe tener al menos 10 caracteres.");
            }
            otro => panic!("se esperaba Validacion, llegó {otro:?}"),
        }
    }

    #[test]
    fn misma_contrasena_da_hashes_distintos_por_la_sal() {
        let primero = hashear("clave-segura-123").unwrap();
        let segundo = hashear("clave-segura-123").unwrap();
        assert_ne!(primero, segundo);
        assert!(verificar("clave-segura-123", &primero));
        assert!(verificar("clave-segura-123", &segundo));
    }

    #[test]
    fn politica_minimo_10() {
        assert!(validar_politica("123456789").is_err());
        assert!(validar_politica("1234567890").is_ok());
        assert!(validar_politica("ñandú-ñandú").is_ok()); // 11 caracteres, más de 11 bytes
    }
}
