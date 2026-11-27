//! Patrón Inyección de dependencias: `EstadoApp` agrupa lo que los handlers necesitan y axum lo entrega con `State`.

use std::sync::Arc;

use crate::auth::limitador::Limitador;

/// Dependencias compartidas de la API (se clona barato en cada petición).
#[derive(Clone)]
pub struct EstadoApp {
    pub pool: sqlx::MySqlPool,
    pub cookie_segura: bool,
    /// Límite de intentos de login por IP, compartido por todas las peticiones.
    pub limitador: Arc<Limitador>,
}
