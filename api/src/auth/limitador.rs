//! Patrón Limitador de tasa (rate limiter) de ventana fija: cuenta las peticiones de cada clave (la IP) dentro de una ventana
//! de tiempo y rechaza las que superan el máximo. Vive en memoria, así que se reinicia con el servidor.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Límite de peticiones por clave: `maximo` cada `ventana`.
pub struct Limitador {
    maximo: u32,
    ventana: Duration,
    /// Por clave: cuándo empezó su ventana actual y cuántas peticiones lleva.
    contadores: Mutex<HashMap<String, (Instant, u32)>>,
}

impl Limitador {
    /// Crea un limitador que deja pasar `maximo` peticiones por clave en cada `ventana`.
    pub fn nuevo(maximo: u32, ventana: Duration) -> Self {
        Limitador { maximo, ventana, contadores: Mutex::new(HashMap::new()) }
    }

    /// Cuenta una petición de `ip`; devuelve `false` si ya agotó su cupo en la ventana actual.
    pub fn permitir(&self, ip: &str) -> bool {
        // Si otro hilo falló con el candado tomado, el mapa sigue siendo válido: se usa igual.
        let mut contadores = self.contadores.lock().unwrap_or_else(|envenenado| envenenado.into_inner());
        let ahora = Instant::now();
        let (inicio, cantidad) = contadores.entry(ip.to_string()).or_insert((ahora, 0));
        if ahora.duration_since(*inicio) >= self.ventana {
            *inicio = ahora;
            *cantidad = 0;
        }
        if *cantidad >= self.maximo {
            return false;
        }
        *cantidad += 1;
        true
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn rechaza_despues_del_maximo_y_separa_por_ip() {
        let limitador = Limitador::nuevo(2, Duration::from_secs(60));
        assert!(limitador.permitir("a"));
        assert!(limitador.permitir("a"));
        assert!(!limitador.permitir("a"));
        assert!(limitador.permitir("b"));
    }

    #[test]
    fn la_ventana_se_reinicia() {
        let limitador = Limitador::nuevo(1, Duration::from_millis(20));
        assert!(limitador.permitir("a"));
        assert!(!limitador.permitir("a"));
        std::thread::sleep(Duration::from_millis(30));
        assert!(limitador.permitir("a"));
    }
}
