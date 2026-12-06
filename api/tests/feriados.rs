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
    let creado = &creado.as_array().unwrap()[0];
    assert_eq!(creado["activo"], true);
    assert_eq!(creado["precargado"], false);
    assert_eq!(creado["recurrente"], false);
    let id = creado["id"].as_u64().unwrap();
    let (estado, _, _) = pedir(
        &app,
        "PUT",
        &format!("/api/feriados/{id}"),
        Some(&rrhh),
        Some(json!({"fecha": "2026-02-16", "nombre": "Carnaval", "activo": false, "recurrente": false})),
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
    assert_eq!(json["mensaje"], "Ya hay un feriado el 25/12/2026.");
    let (_, _, carnaval) = pedir(
        &app,
        "POST",
        "/api/feriados",
        Some(&rrhh),
        Some(json!({"fecha": "2026-02-16", "nombre": "Carnaval"})),
    )
    .await;
    let id = carnaval[0]["id"].as_u64().unwrap();
    let (estado, _, json) = pedir(
        &app,
        "PUT",
        &format!("/api/feriados/{id}"),
        Some(&rrhh),
        Some(json!({"fecha": "2026-12-25", "nombre": "Carnaval", "recurrente": false})),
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

/// Cuenta las filas de `feriados`.
async fn total_de_feriados(pool: &MySqlPool) -> i64 {
    sqlx::query_scalar("SELECT COUNT(*) FROM feriados").fetch_one(pool).await.unwrap()
}

#[sqlx::test]
async fn rrhh_crea_carnaval_de_tres_dias(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let rrhh = sesion_de(&pool, &app, "rrhh@empresa.com", Rol::Rrhh).await;
    let (estado, _, creados) = pedir(
        &app,
        "POST",
        "/api/feriados",
        Some(&rrhh),
        Some(json!({"fecha": "2027-02-15", "fecha_fin": "2027-02-17", "nombre": "Carnaval"})),
    )
    .await;
    assert_eq!(estado, StatusCode::CREATED);
    let fechas: Vec<&str> = creados.as_array().unwrap().iter().map(|f| f["fecha"].as_str().unwrap()).collect();
    assert_eq!(fechas, ["2027-02-15", "2027-02-16", "2027-02-17"]);
    let eventos: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM auditoria WHERE accion = 'feriado_creado'")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(eventos, 3);
}

#[sqlx::test]
async fn rango_con_un_dia_ocupado_no_crea_ninguno(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let rrhh = sesion_de(&pool, &app, "rrhh@empresa.com", Rol::Rrhh).await;
    let (estado, _, _) = pedir(
        &app,
        "POST",
        "/api/feriados",
        Some(&rrhh),
        Some(json!({"fecha": "2027-02-16", "nombre": "Un día"})),
    )
    .await;
    assert_eq!(estado, StatusCode::CREATED);
    let antes = total_de_feriados(&pool).await;
    let (estado, _, json) = pedir(
        &app,
        "POST",
        "/api/feriados",
        Some(&rrhh),
        Some(json!({"fecha": "2027-02-15", "fecha_fin": "2027-02-17", "nombre": "Carnaval"})),
    )
    .await;
    assert_eq!(estado, StatusCode::CONFLICT);
    assert_eq!(json["error"], "feriado_duplicado");
    assert_eq!(json["mensaje"], "Ya hay un feriado el 16/02/2027.");
    assert_eq!(total_de_feriados(&pool).await, antes);
}

#[sqlx::test]
async fn recurrente_nuevo_nombra_la_fecha_del_feriado_existente(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let rrhh = sesion_de(&pool, &app, "rrhh@empresa.com", Rol::Rrhh).await;
    let (estado, _, _) = pedir(
        &app,
        "POST",
        "/api/feriados",
        Some(&rrhh),
        Some(json!({"fecha": "2027-02-16", "nombre": "Un día"})),
    )
    .await;
    assert_eq!(estado, StatusCode::CREATED);
    let (estado, _, json) = pedir(
        &app,
        "POST",
        "/api/feriados",
        Some(&rrhh),
        Some(json!({"fecha": "2026-02-16", "nombre": "Cada año", "recurrente": true})),
    )
    .await;
    assert_eq!(estado, StatusCode::CONFLICT);
    assert_eq!(json["mensaje"], "Ya hay un feriado el 16/02/2027.");
}

#[sqlx::test]
async fn rango_invalido(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let rrhh = sesion_de(&pool, &app, "rrhh@empresa.com", Rol::Rrhh).await;
    for (desde, hasta) in [("2027-02-17", "2027-02-15"), ("2027-02-01", "2027-03-04")] {
        let (estado, _, json) = pedir(
            &app,
            "POST",
            "/api/feriados",
            Some(&rrhh),
            Some(json!({"fecha": desde, "fecha_fin": hasta, "nombre": "Rango"})),
        )
        .await;
        assert_eq!(estado, StatusCode::BAD_REQUEST);
        assert_eq!(json["error"], "rango_invalido");
    }
    // 31 días exactos sí se aceptan.
    let (estado, _, creados) = pedir(
        &app,
        "POST",
        "/api/feriados",
        Some(&rrhh),
        Some(json!({"fecha": "2027-02-01", "fecha_fin": "2027-03-03", "nombre": "Largo"})),
    )
    .await;
    assert_eq!(estado, StatusCode::CREATED);
    assert_eq!(creados.as_array().unwrap().len(), 31);
}

#[sqlx::test]
async fn recurrente_29_febrero(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let rrhh = sesion_de(&pool, &app, "rrhh@empresa.com", Rol::Rrhh).await;
    let (estado, _, json) = pedir(
        &app,
        "POST",
        "/api/feriados",
        Some(&rrhh),
        Some(json!({"fecha": "2028-02-29", "nombre": "Bisiesto", "recurrente": true})),
    )
    .await;
    assert_eq!(estado, StatusCode::BAD_REQUEST);
    assert_eq!(json["error"], "recurrente_29_febrero");
    // Como feriado único sí se puede.
    let (estado, _, _) = pedir(
        &app,
        "POST",
        "/api/feriados",
        Some(&rrhh),
        Some(json!({"fecha": "2028-02-29", "nombre": "Bisiesto"})),
    )
    .await;
    assert_eq!(estado, StatusCode::CREATED);
}

#[sqlx::test]
async fn recurrente_aparece_en_anios_siguientes_con_fecha_proyectada(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let rrhh = sesion_de(&pool, &app, "rrhh@empresa.com", Rol::Rrhh).await;
    let (_, _, creado) = pedir(
        &app,
        "POST",
        "/api/feriados",
        Some(&rrhh),
        Some(json!({"fecha": "2027-03-10", "nombre": "Aniversario", "recurrente": true})),
    )
    .await;
    let id = creado[0]["id"].as_u64().unwrap();
    let (_, _, de_2030) = pedir(&app, "GET", "/api/feriados?anio=2030", Some(&rrhh), None).await;
    let propio = de_2030.as_array().unwrap().iter().find(|f| f["id"] == id).expect("aparece en 2030");
    assert_eq!(propio["fecha"], "2030-03-10");
    assert_eq!(propio["recurrente"], true);
    // Los precargados (recurrentes desde 2026) también llegan a 2030, ordenados por fecha.
    let fechas: Vec<&str> = de_2030.as_array().unwrap().iter().map(|f| f["fecha"].as_str().unwrap()).collect();
    assert_eq!(fechas.len(), 11);
    assert!(fechas.windows(2).all(|par| par[0] <= par[1]));
    // No aparece antes de su año.
    let (_, _, de_2026) = pedir(&app, "GET", "/api/feriados?anio=2026", Some(&rrhh), None).await;
    assert!(de_2026.as_array().unwrap().iter().all(|f| f["id"] != id));
}

#[sqlx::test]
async fn recurrente_cuenta_como_feriado_en_rangos_de_otros_anios(pool: MySqlPool) {
    let desde = "2030-03-10".parse().unwrap();
    sqlx::query(
        "INSERT INTO feriados (fecha, nombre, activo, precargado, recurrente, creado_en, actualizado_en) \
         VALUES ('2027-03-10', 'Aniversario', TRUE, FALSE, TRUE, UTC_TIMESTAMP(3), UTC_TIMESTAMP(3))",
    )
    .execute(&pool)
    .await
    .unwrap();
    let en_2030 = gestio_api::feriados::repo::feriados_activos_entre(&pool, desde, desde).await.unwrap();
    assert!(en_2030.contains(&desde));
    // Ni en 2026 (antes de su año) ni en un día distinto.
    let antes = "2026-03-10".parse().unwrap();
    assert!(gestio_api::feriados::repo::feriados_activos_entre(&pool, antes, antes).await.unwrap().is_empty());
    // El rango que cruza el año trae las ocurrencias de los precargados recurrentes.
    let cruce = gestio_api::feriados::repo::feriados_con_nombre_entre(
        &pool,
        "2026-12-20".parse().unwrap(),
        "2027-01-05".parse().unwrap(),
    )
    .await
    .unwrap();
    let fechas: Vec<String> = cruce.iter().map(|(f, _)| f.to_string()).collect();
    assert_eq!(fechas, ["2026-12-20", "2026-12-25", "2027-01-01"]);
}

#[sqlx::test]
async fn editar_sin_recurrente_se_rechaza_y_no_cambia_nada(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let rrhh = sesion_de(&pool, &app, "rrhh@empresa.com", Rol::Rrhh).await;
    let (id, nombre): (u64, String) =
        sqlx::query_as("SELECT id, nombre FROM feriados WHERE fecha = '2026-01-01'").fetch_one(&pool).await.unwrap();
    let (estado, _, _) = pedir(
        &app,
        "PUT",
        &format!("/api/feriados/{id}"),
        Some(&rrhh),
        Some(json!({"fecha": "2027-01-01", "nombre": nombre, "activo": false})),
    )
    .await;
    assert_eq!(estado, StatusCode::BAD_REQUEST);
    let (fecha, activo, recurrente): (String, bool, bool) =
        sqlx::query_as("SELECT CAST(fecha AS CHAR), activo, recurrente FROM feriados WHERE id = ?")
            .bind(id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!((fecha.as_str(), activo, recurrente), ("2026-01-01", true, true));
}

#[sqlx::test]
async fn editar_recurrente_conserva_el_anio_original(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let rrhh = sesion_de(&pool, &app, "rrhh@empresa.com", Rol::Rrhh).await;
    let (id, nombre): (u64, String) =
        sqlx::query_as("SELECT id, nombre FROM feriados WHERE fecha = '2026-01-01'").fetch_one(&pool).await.unwrap();
    // La web envía la fecha proyectada (2030) y el feriado sigue siendo recurrente.
    let (estado, _, json) = pedir(
        &app,
        "PUT",
        &format!("/api/feriados/{id}"),
        Some(&rrhh),
        Some(json!({"fecha": "2030-01-02", "nombre": nombre, "activo": true, "recurrente": true})),
    )
    .await;
    assert_eq!(estado, StatusCode::OK);
    assert_eq!(json["fecha"], "2026-01-02");
    // Si deja de ser recurrente se guarda la fecha enviada tal cual.
    let (estado, _, json) = pedir(
        &app,
        "PUT",
        &format!("/api/feriados/{id}"),
        Some(&rrhh),
        Some(json!({"fecha": "2030-01-02", "nombre": nombre, "activo": true, "recurrente": false})),
    )
    .await;
    assert_eq!(estado, StatusCode::OK);
    assert_eq!(json["fecha"], "2030-01-02");
    assert_eq!(json["recurrente"], false);
}

#[sqlx::test]
async fn precargados_son_recurrentes_y_sin_copia_2027(pool: MySqlPool) {
    let recurrentes: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM feriados WHERE precargado AND recurrente")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(recurrentes, 10);
    assert_eq!(total_de_feriados(&pool).await, 10);
    let de_2027: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM feriados WHERE YEAR(fecha) = 2027")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(de_2027, 0);
    let nombre: String = sqlx::query_scalar("SELECT nombre FROM feriados WHERE fecha = '2026-12-20'")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(nombre, "Día de Duelo Nacional");
}
