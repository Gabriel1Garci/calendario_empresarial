//! Funciones puras (patrón Token opaco + hash): el token que recibe el cliente es aleatorio y sin
//! significado; en la base solo se guarda su SHA-256, así una fuga de la tabla de sesiones no sirve para entrar.

use argon2::password_hash::rand_core::{OsRng, RngCore};
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use sha2::{Digest, Sha256};

/// Crea un token nuevo: 32 bytes aleatorios en base64 url-safe sin relleno (43 caracteres).
pub fn generar_token() -> String {
    let mut bytes = [0u8; 32];
    OsRng.fill_bytes(&mut bytes);
    URL_SAFE_NO_PAD.encode(bytes)
}

/// Calcula el SHA-256 del token en hexadecimal minúscula (64 caracteres); es lo único que se persiste.
pub fn hash_token(token: &str) -> String {
    Sha256::digest(token.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn tokens() {
        let t = generar_token();
        assert_eq!(t.len(), 43);
        assert_ne!(t, generar_token());
        assert_eq!(hash_token("abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }

    #[test]
    fn token_solo_usa_caracteres_url_safe_y_hash_mide_64() {
        let t = generar_token();
        assert!(t.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'));
        assert_eq!(hash_token(&t).len(), 64);
    }
}
