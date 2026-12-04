//! Patrón Fábrica de pruebas: arma la app real sobre una base temporal y ofrece `pedir` para llamarla sin red.
#![allow(dead_code)] // cada archivo de pruebas usa solo algunos de estos ayudantes

use axum::body::Body;
use axum::http::{HeaderMap, Request, StatusCode};
use axum::Router;
use std::sync::Arc;
use std::time::Duration;

use gestio_api::app::construir_app;
use gestio_api::auth::contrasena::hashear;
use gestio_api::auth::limitador::Limitador;
use gestio_api::estado::EstadoApp;
use gestio_api::roles::Rol;
use gestio_api::usuarios::modelo::NuevoUsuario;
use gestio_api::usuarios::repo;
use http_body_util::BodyExt;
use sqlx::MySqlPool;
use tower::ServiceExt;

/// Construye la app con un pool de prueba (cookies sin `Secure`, porque las pruebas no usan https).
/// Cada app tiene su propio limitador (10 intentos por minuto), así las pruebas no se afectan entre sí.
pub async fn app_de_prueba(pool: MySqlPool) -> Router {
    let limitador = Arc::new(Limitador::nuevo(10, Duration::from_secs(60)));
    construir_app(EstadoApp { pool, cookie_segura: false, limitador })
}

/// Crea un usuario real en la base (cédula derivada de la parte local del correo; máximo 20 caracteres) y devuelve su id.
pub async fn crear_usuario(pool: &MySqlPool, correo: &str, contrasena: &str, rol: Rol, debe_cambiar: bool) -> u64 {
    let nuevo = NuevoUsuario {
        nombre: "Ana".into(),
        apellido: "Prueba".into(),
        cedula: format!("CED-{}", correo.split('@').next().unwrap_or(correo)),
        correo: correo.into(),
        rol,
        departamento_id: None,
        fecha_ingreso: None,
        salario_mensual: None,
        contrasena_inicial: contrasena.into(),
    };
    let hash = hashear(contrasena).expect("hash de prueba");
    let id = repo::insertar(pool, &nuevo, &hash).await.expect("insertar usuario de prueba");
    if !debe_cambiar {
        sqlx::query("UPDATE usuarios SET debe_cambiar_contrasena = FALSE WHERE id = ?")
            .bind(id)
            .execute(pool)
            .await
            .expect("quitar debe_cambiar_contrasena");
    }
    id
}

/// Inicia sesión y devuelve el estado y la cookie lista para la cabecera `Cookie` ("gl_sesion=<token>").
pub async fn login(app: &Router, correo: &str, contrasena: &str) -> (StatusCode, Option<String>) {
    let cuerpo = serde_json::json!({"correo": correo, "contrasena": contrasena});
    let (estado, cabeceras, _) = pedir(app, "POST", "/api/auth/login", None, Some(cuerpo)).await;
    let cookie = cabeceras
        .get("set-cookie")
        .and_then(|valor| valor.to_str().ok())
        .and_then(|valor| valor.split(';').next())
        .map(str::to_string);
    (estado, cookie)
}

/// Hace una petición desde la IP de prueba por defecto (10.0.0.1).
pub async fn pedir(
    app: &Router,
    metodo: &str,
    ruta: &str,
    cookie: Option<&str>,
    cuerpo: Option<serde_json::Value>,
) -> (StatusCode, HeaderMap, serde_json::Value) {
    pedir_desde(app, "10.0.0.1", metodo, ruta, cookie, cuerpo).await
}

/// Hace una petición eligiendo la IP de origen (cabecera `X-Forwarded-For`).
pub async fn pedir_desde(
    app: &Router,
    ip: &str,
    metodo: &str,
    ruta: &str,
    cookie: Option<&str>,
    cuerpo: Option<serde_json::Value>,
) -> (StatusCode, HeaderMap, serde_json::Value) {
    let mut peticion = Request::builder()
        .method(metodo)
        .uri(ruta)
        .header("X-Forwarded-For", ip);
    if metodo != "GET" && metodo != "HEAD" && metodo != "OPTIONS" {
        peticion = peticion.header("X-Gestio", "1");
    }
    if let Some(cookie) = cookie {
        peticion = peticion.header("Cookie", cookie);
    }
    let cuerpo_http = match cuerpo {
        Some(json) => {
            peticion = peticion.header("Content-Type", "application/json");
            Body::from(json.to_string())
        }
        None => Body::empty(),
    };
    let respuesta = app
        .clone()
        .oneshot(peticion.body(cuerpo_http).expect("petición de prueba válida"))
        .await
        .expect("el router no falla");
    let estado = respuesta.status();
    let cabeceras = respuesta.headers().clone();
    let bytes = respuesta.into_body().collect().await.expect("cuerpo legible").to_bytes();
    let json = if bytes.is_empty() {
        serde_json::Value::Null
    } else {
        serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null)
    };
    (estado, cabeceras, json)
}
pub mod solicitudes;
pub mod planilla;
pub mod registros;
