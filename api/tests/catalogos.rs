//! Pruebas de la API de catálogos (tipos de permiso, motivos de incidencia) y de los recargos de horas extra.
//! Patrón: pruebas de integración contra MariaDB real (`#[sqlx::test]`) llamando al router sin red.

mod comun;

use axum::http::StatusCode;
use gestio_api::roles::Rol;
use serde_json::{json, Value};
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
async fn tipos_precargados_con_goce(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let colab = sesion_de(&pool, &app, "colab@empresa.com", Rol::Colaborador).await;
    let (estado, _, json) = pedir(&app, "GET", "/api/catalogos/tipos-permiso", Some(&colab), None).await;
    assert_eq!(estado, StatusCode::OK);
    let filas = json.as_array().unwrap();
    assert_eq!(filas.len(), 7);
    let tramite = filas.iter().find(|t| t["nombre"] == "Trámite personal").unwrap();
    assert_eq!(tramite["con_goce_por_defecto"], false);
}

#[sqlx::test]
async fn rrhh_crea_y_desactiva_tipo_y_motivo(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let rrhh = sesion_de(&pool, &app, "rrhh@empresa.com", Rol::Rrhh).await;
    let colab = sesion_de(&pool, &app, "colab@empresa.com", Rol::Colaborador).await;

    let (estado, _, tipo) = pedir(
        &app,
        "POST",
        "/api/catalogos/tipos-permiso",
        Some(&rrhh),
        Some(json!({"nombre": " Mudanza ", "con_goce_por_defecto": false})),
    )
    .await;
    assert_eq!(estado, StatusCode::CREATED);
    assert_eq!(tipo["nombre"], "Mudanza");
    assert_eq!(tipo["activo"], true);
    let id = tipo["id"].as_u64().unwrap();
    let (estado, _, _) = pedir(
        &app,
        "PUT",
        &format!("/api/catalogos/tipos-permiso/{id}"),
        Some(&rrhh),
        Some(json!({"nombre": "Mudanza", "con_goce_por_defecto": false, "activo": false})),
    )
    .await;
    assert_eq!(estado, StatusCode::OK);
    let (_, _, para_colab) = pedir(&app, "GET", "/api/catalogos/tipos-permiso", Some(&colab), None).await;
    assert_eq!(para_colab.as_array().unwrap().len(), 7);
    let (_, _, para_rrhh) = pedir(&app, "GET", "/api/catalogos/tipos-permiso", Some(&rrhh), None).await;
    assert_eq!(para_rrhh.as_array().unwrap().len(), 8);

    let (estado, _, motivo) =
        pedir(&app, "POST", "/api/catalogos/motivos", Some(&rrhh), Some(json!({"nombre": "Clima"}))).await;
    assert_eq!(estado, StatusCode::CREATED);
    let id = motivo["id"].as_u64().unwrap();
    let (estado, _, _) = pedir(
        &app,
        "PUT",
        &format!("/api/catalogos/motivos/{id}"),
        Some(&rrhh),
        Some(json!({"nombre": "Clima", "activo": false})),
    )
    .await;
    assert_eq!(estado, StatusCode::OK);
    let (_, _, para_colab) = pedir(&app, "GET", "/api/catalogos/motivos", Some(&colab), None).await;
    assert_eq!(para_colab.as_array().unwrap().len(), 5);
    let (estado, _, _) =
        pedir(&app, "PUT", "/api/catalogos/motivos/999999", Some(&rrhh), Some(json!({"nombre": "X"}))).await;
    assert_eq!(estado, StatusCode::NOT_FOUND);
}

#[sqlx::test]
async fn nombre_repetido_da_409(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let rrhh = sesion_de(&pool, &app, "rrhh@empresa.com", Rol::Rrhh).await;
    let (estado, _, json) = pedir(
        &app,
        "POST",
        "/api/catalogos/tipos-permiso",
        Some(&rrhh),
        Some(json!({"nombre": "Duelo", "con_goce_por_defecto": true})),
    )
    .await;
    assert_eq!(estado, StatusCode::CONFLICT);
    assert_eq!(json["error"], "nombre_duplicado");
    let (estado, _, json) =
        pedir(&app, "POST", "/api/catalogos/motivos", Some(&rrhh), Some(json!({"nombre": "Enfermedad"}))).await;
    assert_eq!(estado, StatusCode::CONFLICT);
    assert_eq!(json["error"], "nombre_duplicado");
}

#[sqlx::test]
async fn recargos_por_defecto_y_cambio_auditado(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let rrhh = sesion_de(&pool, &app, "rrhh@empresa.com", Rol::Rrhh).await;
    let (estado, _, mut recargos) = pedir(&app, "GET", "/api/catalogos/recargos", Some(&rrhh), None).await;
    assert_eq!(estado, StatusCode::OK);
    assert_eq!(recargos["recargo_feriado"], "1.50");
    recargos["recargo_feriado"] = json!("2.00");
    let (estado, _, _) = pedir(&app, "PUT", "/api/catalogos/recargos", Some(&rrhh), Some(recargos)).await;
    assert_eq!(estado, StatusCode::OK);
    let (_, _, de_nuevo) = pedir(&app, "GET", "/api/catalogos/recargos", Some(&rrhh), None).await;
    assert_eq!(de_nuevo["recargo_feriado"], "2.00");
    let (anterior, nuevo): (String, String) = sqlx::query_as(
        "SELECT CAST(valor_anterior AS CHAR), CAST(valor_nuevo AS CHAR) FROM auditoria \
         WHERE accion = 'recargos_cambiados' AND entidad_id = 'recargos_horas_extra'",
    )
    .fetch_one(&pool)
    .await
    .expect("evento recargos_cambiados");
    let anterior: Value = serde_json::from_str(&anterior).unwrap();
    let nuevo: Value = serde_json::from_str(&nuevo).unwrap();
    assert_eq!(anterior, json!({"recargo_feriado": "1.50"}));
    assert_eq!(nuevo, json!({"recargo_feriado": "2.00"}));
}

#[sqlx::test]
async fn recargo_invalido_da_400(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let rrhh = sesion_de(&pool, &app, "rrhh@empresa.com", Rol::Rrhh).await;
    let (_, _, mut recargos) = pedir(&app, "GET", "/api/catalogos/recargos", Some(&rrhh), None).await;
    recargos["recargo_feriado"] = json!("-1");
    let (estado, _, json) = pedir(&app, "PUT", "/api/catalogos/recargos", Some(&rrhh), Some(recargos)).await;
    assert_eq!(estado, StatusCode::BAD_REQUEST);
    assert_eq!(json["error"], "recargo_invalido");
}

#[sqlx::test]
async fn colaborador_no_ve_recargos(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let colab = sesion_de(&pool, &app, "colab@empresa.com", Rol::Colaborador).await;
    let (estado, _, _) = pedir(&app, "GET", "/api/catalogos/recargos", Some(&colab), None).await;
    assert_eq!(estado, StatusCode::FORBIDDEN);
}

/// Último evento de auditoría de esa acción: (entidad, valor_anterior, valor_nuevo).
async fn ultimo_evento(pool: &MySqlPool, accion: &str) -> (String, Option<Value>, Option<Value>) {
    let (entidad, anterior, nuevo): (String, Option<String>, Option<String>) = sqlx::query_as(
        "SELECT entidad, CAST(valor_anterior AS CHAR), CAST(valor_nuevo AS CHAR) \
         FROM auditoria WHERE accion = ? ORDER BY id DESC LIMIT 1",
    )
    .bind(accion)
    .fetch_one(pool)
    .await
    .unwrap_or_else(|_| panic!("evento {accion}"));
    let convertir = |texto: Option<String>| texto.map(|t| serde_json::from_str(&t).unwrap());
    (entidad, convertir(anterior), convertir(nuevo))
}

#[sqlx::test]
async fn catalogos_auditan_creacion_y_edicion(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let rrhh = sesion_de(&pool, &app, "rrhh@empresa.com", Rol::Rrhh).await;
    let (_, _, tipo) = pedir(
        &app,
        "POST",
        "/api/catalogos/tipos-permiso",
        Some(&rrhh),
        Some(json!({"nombre": "Mudanza", "con_goce_por_defecto": false})),
    )
    .await;
    let (entidad, _, nuevo) = ultimo_evento(&pool, "tipo_permiso_creado").await;
    assert_eq!(entidad, "tipo_permiso");
    assert_eq!(nuevo.unwrap()["nombre"], "Mudanza");
    let id = tipo["id"].as_u64().unwrap();
    pedir(
        &app,
        "PUT",
        &format!("/api/catalogos/tipos-permiso/{id}"),
        Some(&rrhh),
        Some(json!({"nombre": "Mudanza", "con_goce_por_defecto": true})),
    )
    .await;
    let (entidad, anterior, nuevo) = ultimo_evento(&pool, "tipo_permiso_editado").await;
    assert_eq!(entidad, "tipo_permiso");
    assert_eq!(anterior.unwrap(), json!({"con_goce_por_defecto": false}));
    assert_eq!(nuevo.unwrap(), json!({"con_goce_por_defecto": true}));

    let (_, _, motivo) =
        pedir(&app, "POST", "/api/catalogos/motivos", Some(&rrhh), Some(json!({"nombre": "Clima"}))).await;
    let (entidad, _, nuevo) = ultimo_evento(&pool, "motivo_creado").await;
    assert_eq!(entidad, "motivo_incidencia");
    assert_eq!(nuevo.unwrap()["nombre"], "Clima");
    let id = motivo["id"].as_u64().unwrap();
    pedir(
        &app,
        "PUT",
        &format!("/api/catalogos/motivos/{id}"),
        Some(&rrhh),
        Some(json!({"nombre": "Clima", "activo": false})),
    )
    .await;
    let (entidad, anterior, nuevo) = ultimo_evento(&pool, "motivo_editado").await;
    assert_eq!(entidad, "motivo_incidencia");
    assert_eq!(anterior.unwrap(), json!({"activo": true}));
    assert_eq!(nuevo.unwrap(), json!({"activo": false}));
}

#[sqlx::test]
async fn recargos_iguales_con_otra_escala_no_auditan(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let rrhh = sesion_de(&pool, &app, "rrhh@empresa.com", Rol::Rrhh).await;
    let (_, _, mut recargos) = pedir(&app, "GET", "/api/catalogos/recargos", Some(&rrhh), None).await;
    recargos["recargo_feriado"] = json!("1.5");
    let (estado, _, _) = pedir(&app, "PUT", "/api/catalogos/recargos", Some(&rrhh), Some(recargos)).await;
    assert_eq!(estado, StatusCode::OK);
    let (total,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM auditoria WHERE accion = 'recargos_cambiados'")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(total, 0);
}

// ---------- Nombre de la empresa (público) ----------

#[sqlx::test]
async fn empresa_sin_sesion_da_nombre_de_fabrica(pool: MySqlPool) {
    let app = app_de_prueba(pool).await;
    let (estado, _, json) = pedir(&app, "GET", "/api/empresa", None, None).await;
    assert_eq!(estado, StatusCode::OK);
    assert_eq!(json, json!({"nombre": "Gestio Libre S.A."}));
}

#[sqlx::test]
async fn empresa_da_el_nombre_que_guarda_rrhh(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let rrhh = sesion_de(&pool, &app, "rrhh@empresa.com", Rol::Rrhh).await;
    let (estado, _, mut parametros) = pedir(&app, "GET", "/api/catalogos/planilla", Some(&rrhh), None).await;
    assert_eq!(estado, StatusCode::OK);
    parametros["empresa_nombre"] = json!("  Comercial Istmo S.A.  ");
    let (estado, _, _) = pedir(&app, "PUT", "/api/catalogos/planilla", Some(&rrhh), Some(parametros)).await;
    assert_eq!(estado, StatusCode::OK);

    let (estado, _, json) = pedir(&app, "GET", "/api/empresa", None, None).await;
    assert_eq!(estado, StatusCode::OK);
    assert_eq!(json, json!({"nombre": "Comercial Istmo S.A."}));
}

#[sqlx::test]
async fn empresa_con_cookie_vencida_responde_igual(pool: MySqlPool) {
    let app = app_de_prueba(pool).await;
    let (estado, _, json) = pedir(&app, "GET", "/api/empresa", Some("gl_sesion=token-que-no-existe"), None).await;
    assert_eq!(estado, StatusCode::OK);
    assert_eq!(json["nombre"], "Gestio Libre S.A.");
}
