//! Patrón Punto de entrada / Composición de la aplicación: lee la configuración, conecta a MariaDB, aplica migraciones y levanta el servidor.

use std::sync::Arc;
use std::time::Duration;

use gestio_api::app::construir_app;
use gestio_api::auth::limitador::Limitador;
use gestio_api::crear_admin_inicial;
use gestio_api::config::Config;
use gestio_api::estado::EstadoApp;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt::init();
    let config = Config::desde_entorno()?;
    let pool = sqlx::mysql::MySqlPoolOptions::new().max_connections(10).connect(&config.url_base_datos).await?;
    sqlx::migrate!("./migrations").run(&pool).await?;
    crear_admin_inicial(&pool, &config).await?;
    // Intentos de login por minuto y por IP (10 por defecto; configurable con LIMITE_LOGIN_POR_MINUTO).
    let limitador = Arc::new(Limitador::nuevo(config.limite_login_por_minuto, Duration::from_secs(60)));
    let app = construir_app(EstadoApp { pool, cookie_segura: config.cookie_segura, limitador });
    let escucha = tokio::net::TcpListener::bind(("0.0.0.0", config.puerto)).await?;
    tracing::info!("API escuchando en el puerto {}", config.puerto);
    axum::serve(escucha, app).await?;
    Ok(())
}
