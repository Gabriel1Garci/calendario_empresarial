//! Patrón Inyección de dependencias: `EstadoApp` agrupa lo que los handlers necesitan y axum lo entrega con `State`.

/// Dependencias compartidas de la API (se clona barato en cada petición).
#[derive(Clone)]
pub struct EstadoApp {
    pub pool: sqlx::MySqlPool,
    pub cookie_segura: bool,
}
