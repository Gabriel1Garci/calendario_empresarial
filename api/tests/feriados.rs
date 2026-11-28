//! Pruebas de la API de feriados (cualquier sesión lee, RRHH escribe).
//! Patrón: pruebas de integración contra MariaDB real (`#[sqlx::test]`) llamando al router sin red.

mod comun;

use axum::http::StatusCode;
use gestio_api::roles::Rol;
use serde_json::json;
use sqlx::MySqlPool;

use comun::{app_de_prueba, crear_usuario, login, pedir};

const CONTRASENA: &str = "clave-segura-123";

/// Crea un usuario con ese rol, inicia sesión y devuelve la cookie.
async fn sesion_de(pool: &MySqlPool, app: &axum::Router, correo: &str, rol: Rol) -> String {
    crear_usuario(pool, correo, CONTRASENA, rol, false).await;
    let (estado, cookie) = login(app, correo, CONTRASENA).await;
    assert_eq!(estado, StatusCode::OK);
    cookie.expect("cookie de sesión")
}

#[sqlx::test]
async fn lista_precargados_de_2026(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let cookie = sesion_de(&pool, &app, "colab@empresa.com", Rol::Colaborador).await;
    let (estado, _, json) = pedir(&app, "GET", "/api/feriados?anio=2026", Some(&cookie), None).await;
    assert_eq!(estado, StatusCode::OK);
    let filas = json.as_array().unwrap();
    assert_eq!(filas.len(), 10);
    assert!(filas.iter().all(|f| f["precargado"] == true));
}

#[sqlx::test]
async fn rrhh_agrega_carnaval_y_lo_desactiva(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let rrhh = sesion_de(&pool, &app, "rrhh@empresa.com", Rol::Rrhh).await;
    let colab = sesion_de(&pool, &app, "colab@empresa.com", Rol::Colaborador).await;
    let (estado, _, creado) = pedir(
        &app,
        "POST",
        "/api/feriados",
        Some(&rrhh),
        Some(json!({"fecha": "2026-02-16", "nombre": "Carnaval"})),
    )
    .await;
    assert_eq!(estado, StatusCode::CREATED);
    assert_eq!(creado["activo"], true);
    assert_eq!(creado["precargado"], false);
    let id = creado["id"].as_u64().unwrap();
    let (estado, _, _) = pedir(
        &app,
        "PUT",
        &format!("/api/feriados/{id}"),
        Some(&rrhh),
        Some(json!({"fecha": "2026-02-16", "nombre": "Carnaval", "activo": false})),
    )
    .await;
    assert_eq!(estado, StatusCode::OK);
    let (_, _, para_colab) = pedir(&app, "GET", "/api/feriados?anio=2026", Some(&colab), None).await;
    assert_eq!(para_colab.as_array().unwrap().len(), 10);
    let (_, _, para_rrhh) = pedir(&app, "GET", "/api/feriados?anio=2026", Some(&rrhh), None).await;
    assert_eq!(para_rrhh.as_array().unwrap().len(), 11);
    let (accion,): (String,) =
        sqlx::query_as("SELECT accion FROM auditoria WHERE entidad = 'feriado' ORDER BY id DESC LIMIT 1")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(accion, "feriado_editado");
}

#[sqlx::test]
async fn fecha_repetida_al_crear_o_editar_da_409(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let rrhh = sesion_de(&pool, &app, "rrhh@empresa.com", Rol::Rrhh).await;
    // El 25 de diciembre ya viene precargado.
    let (estado, _, json) = pedir(
        &app,
        "POST",
        "/api/feriados",
        Some(&rrhh),
        Some(json!({"fecha": "2026-12-25", "nombre": "Otra"})),
    )
    .await;
    assert_eq!(estado, StatusCode::CONFLICT);
    assert_eq!(json["error"], "feriado_duplicado");
    let (_, _, carnaval) = pedir(
        &app,
        "POST",
        "/api/feriados",
        Some(&rrhh),
        Some(json!({"fecha": "2026-02-16", "nombre": "Carnaval"})),
    )
    .await;
    let id = carnaval["id"].as_u64().unwrap();
    let (estado, _, json) = pedir(
        &app,
        "PUT",
        &format!("/api/feriados/{id}"),
        Some(&rrhh),
        Some(json!({"fecha": "2026-12-25", "nombre": "Carnaval"})),
    )
    .await;
    assert_eq!(estado, StatusCode::CONFLICT);
    assert_eq!(json["error"], "feriado_duplicado");
}

#[sqlx::test]
async fn colaborador_no_puede_crear(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let colab = sesion_de(&pool, &app, "colab@empresa.com", Rol::Colaborador).await;
    let (estado, _, _) = pedir(
        &app,
        "POST",
        "/api/feriados",
        Some(&colab),
        Some(json!({"fecha": "2026-02-16", "nombre": "Carnaval"})),
    )
    .await;
    assert_eq!(estado, StatusCode::FORBIDDEN);
}

#[sqlx::test]
async fn anio_invalido(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let colab = sesion_de(&pool, &app, "colab@empresa.com", Rol::Colaborador).await;
    let (estado, _, json) = pedir(&app, "GET", "/api/feriados?anio=1800", Some(&colab), None).await;
    assert_eq!(estado, StatusCode::BAD_REQUEST);
    assert_eq!(json["error"], "anio_invalido");
}

#[sqlx::test]
async fn anio_no_numerico_da_400_json(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let colab = sesion_de(&pool, &app, "colab@empresa.com", Rol::Colaborador).await;
    let (estado, _, json) = pedir(&app, "GET", "/api/feriados?anio=abc", Some(&colab), None).await;
    assert_eq!(estado, StatusCode::BAD_REQUEST);
    assert_eq!(json["error"], "consulta_invalida");
}
