//! Punto de entrada: lee la configuración, conecta a MariaDB, aplica migraciones y levanta el servidor.

use gestio_api::app::construir_app;
use gestio_api::config::Config;
use gestio_api::estado::EstadoApp;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt::init();
    let config = Config::desde_entorno()?;
    let pool = sqlx::mysql::MySqlPoolOptions::new().max_connections(10).connect(&config.url_base_datos).await?;
    sqlx::migrate!("./migrations").run(&pool).await?;
    let app = construir_app(EstadoApp { pool, cookie_segura: config.cookie_segura });
    let escucha = tokio::net::TcpListener::bind(("0.0.0.0", config.puerto)).await?;
    tracing::info!("API escuchando en el puerto {}", config.puerto);
    axum::serve(escucha, app).await?;
    Ok(())
}
