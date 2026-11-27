//! Pruebas de autenticación: login, sesión en cookie, bloqueo, límite por IP, CSRF y admin inicial.
//! Patrón: pruebas de integración contra MariaDB real (`#[sqlx::test]`) llamando al router sin red.

mod comun;

use axum::http::StatusCode;
use gestio_api::config::Config;
use gestio_api::crear_admin_inicial;
use gestio_api::roles::Rol;
use serde_json::json;
use sqlx::MySqlPool;

use comun::{app_de_prueba, crear_usuario, login, pedir, pedir_desde};

const CONTRASENA: &str = "clave-segura-123";

/// Intenta un login y devuelve estado y cuerpo JSON (sin cookie).
async fn intentar_login(app: &axum::Router, correo: &str, contrasena: &str) -> (StatusCode, serde_json::Value) {
    let cuerpo = json!({"correo": correo, "contrasena": contrasena});
    let (estado, _, json) = pedir(app, "POST", "/api/auth/login", None, Some(cuerpo)).await;
    (estado, json)
}

/// Lee `intentos_fallidos` y `bloqueado` del usuario.
async fn contadores(pool: &MySqlPool, id: u64) -> (i32, bool) {
    sqlx::query_as("SELECT intentos_fallidos, bloqueado FROM usuarios WHERE id = ?")
        .bind(id)
        .fetch_one(pool)
        .await
        .unwrap()
}

#[sqlx::test]
async fn login_correcto_pone_cookie_segura(pool: MySqlPool) {
    crear_usuario(&pool, "ana@empresa.com", CONTRASENA, Rol::Colaborador, false).await;
    let app = app_de_prueba(pool).await;
    let cuerpo = json!({"correo": "ana@empresa.com", "contrasena": CONTRASENA});
    let (estado, cabeceras, json) = pedir(&app, "POST", "/api/auth/login", None, Some(cuerpo)).await;
    assert_eq!(estado, StatusCode::OK);
    let cookie = cabeceras.get("set-cookie").unwrap().to_str().unwrap();
    for trozo in ["gl_sesion=", "HttpOnly", "SameSite=Strict", "Path=/"] {
        assert!(cookie.contains(trozo), "falta {trozo} en {cookie}");
    }
    assert_eq!(json["correo"], "ana@empresa.com");
}

#[sqlx::test]
async fn login_ignora_mayusculas_y_espacios(pool: MySqlPool) {
    crear_usuario(&pool, "ana@empresa.com", CONTRASENA, Rol::Colaborador, false).await;
    let app = app_de_prueba(pool).await;
    let (estado, cookie) = login(&app, " Ana@Empresa.COM ", CONTRASENA).await;
    assert_eq!(estado, StatusCode::OK);
    assert!(cookie.is_some());
}

#[sqlx::test]
async fn contrasena_incorrecta_da_401_y_cuenta(pool: MySqlPool) {
    let id = crear_usuario(&pool, "ana@empresa.com", CONTRASENA, Rol::Colaborador, false).await;
    let app = app_de_prueba(pool.clone()).await;
    let (estado, json) = intentar_login(&app, "ana@empresa.com", "otra-clave-123").await;
    assert_eq!(estado, StatusCode::UNAUTHORIZED);
    assert_eq!(json["error"], "credenciales_invalidas");
    assert_eq!(contadores(&pool, id).await, (1, false));
}

#[sqlx::test]
async fn correo_inexistente_da_el_mismo_401(pool: MySqlPool) {
    crear_usuario(&pool, "ana@empresa.com", CONTRASENA, Rol::Colaborador, false).await;
    let app = app_de_prueba(pool).await;
    let (estado_real, json_real) = intentar_login(&app, "ana@empresa.com", "otra-clave-123").await;
    let (estado_falso, json_falso) = intentar_login(&app, "nadie@empresa.com", "otra-clave-123").await;
    assert_eq!(estado_real, estado_falso);
    assert_eq!(json_real, json_falso);
    assert_eq!(json_falso["mensaje"], "Correo o contraseña incorrectos.");
}

#[sqlx::test]
async fn quinto_fallo_bloquea_y_luego_ni_la_correcta(pool: MySqlPool) {
    crear_usuario(&pool, "ana@empresa.com", CONTRASENA, Rol::Colaborador, false).await;
    let app = app_de_prueba(pool.clone()).await;
    for _ in 0..4 {
        let (estado, _) = intentar_login(&app, "ana@empresa.com", "otra-clave-123").await;
        assert_eq!(estado, StatusCode::UNAUTHORIZED);
    }
    let (estado, json) = intentar_login(&app, "ana@empresa.com", "otra-clave-123").await;
    assert_eq!(estado, StatusCode::LOCKED);
    assert_eq!(json["error"], "usuario_bloqueado");
    let (estado, _) = intentar_login(&app, "ana@empresa.com", CONTRASENA).await;
    assert_eq!(estado, StatusCode::LOCKED);
    let (cantidad,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM auditoria WHERE accion = 'usuario_bloqueado'")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(cantidad, 1);
}

#[sqlx::test]
async fn fallos_simultaneos_no_pierden_cuenta(pool: MySqlPool) {
    let id = crear_usuario(&pool, "ana@empresa.com", CONTRASENA, Rol::Colaborador, false).await;
    let app = app_de_prueba(pool.clone()).await;
    let intentos = (0..5).map(|_| intentar_login(&app, "ana@empresa.com", "otra-clave-123"));
    futures::future::join_all(intentos).await;
    assert_eq!(contadores(&pool, id).await, (5, true));
}

#[sqlx::test]
async fn login_exitoso_reinicia_intentos(pool: MySqlPool) {
    let id = crear_usuario(&pool, "ana@empresa.com", CONTRASENA, Rol::Colaborador, false).await;
    let app = app_de_prueba(pool.clone()).await;
    intentar_login(&app, "ana@empresa.com", "otra-clave-123").await;
    intentar_login(&app, "ana@empresa.com", "otra-clave-123").await;
    let (estado, _) = login(&app, "ana@empresa.com", CONTRASENA).await;
    assert_eq!(estado, StatusCode::OK);
    assert_eq!(contadores(&pool, id).await, (0, false));
}

#[sqlx::test]
async fn yo_sin_cookie_da_401(pool: MySqlPool) {
    let app = app_de_prueba(pool).await;
    let (estado, _, _) = pedir(&app, "GET", "/api/auth/yo", None, None).await;
    assert_eq!(estado, StatusCode::UNAUTHORIZED);
}

#[sqlx::test]
async fn yo_con_cookie_devuelve_usuario_sin_hash(pool: MySqlPool) {
    crear_usuario(&pool, "ana@empresa.com", CONTRASENA, Rol::Supervisor, false).await;
    let app = app_de_prueba(pool).await;
    let (_, cookie) = login(&app, "ana@empresa.com", CONTRASENA).await;
    let (estado, _, json) = pedir(&app, "GET", "/api/auth/yo", cookie.as_deref(), None).await;
    assert_eq!(estado, StatusCode::OK);
    assert_eq!(json["correo"], "ana@empresa.com");
    assert_eq!(json["rol"], "supervisor");
    assert!(json.get("hash_contrasena").is_none());
}

#[sqlx::test]
async fn logout_invalida_la_sesion(pool: MySqlPool) {
    crear_usuario(&pool, "ana@empresa.com", CONTRASENA, Rol::Colaborador, false).await;
    let app = app_de_prueba(pool).await;
    let (_, cookie) = login(&app, "ana@empresa.com", CONTRASENA).await;
    let (estado, _, _) = pedir(&app, "POST", "/api/auth/logout", cookie.as_deref(), None).await;
    assert_eq!(estado, StatusCode::NO_CONTENT);
    let (estado, _, _) = pedir(&app, "GET", "/api/auth/yo", cookie.as_deref(), None).await;
    assert_eq!(estado, StatusCode::UNAUTHORIZED);
}

#[sqlx::test]
async fn sesion_inactiva_8h_vence(pool: MySqlPool) {
    crear_usuario(&pool, "ana@empresa.com", CONTRASENA, Rol::Colaborador, false).await;
    let app = app_de_prueba(pool.clone()).await;
    let (_, cookie) = login(&app, "ana@empresa.com", CONTRASENA).await;
    sqlx::query("UPDATE sesiones SET ultima_actividad = UTC_TIMESTAMP(3) - INTERVAL 481 MINUTE")
        .execute(&pool)
        .await
        .unwrap();
    let (estado, _, _) = pedir(&app, "GET", "/api/auth/yo", cookie.as_deref(), None).await;
    assert_eq!(estado, StatusCode::UNAUTHORIZED);
}

#[sqlx::test]
async fn post_sin_x_gestio_da_403_csrf(pool: MySqlPool) {
    let app = app_de_prueba(pool).await;
    // Petición armada a mano: los ayudantes de `comun` siempre agregan X-Gestio.
    let peticion = axum::http::Request::builder()
        .method("POST")
        .uri("/api/auth/logout")
        .body(axum::body::Body::empty())
        .unwrap();
    let respuesta = tower::ServiceExt::oneshot(app.clone(), peticion).await.unwrap();
    assert_eq!(respuesta.status(), StatusCode::FORBIDDEN);
    let bytes = http_body_util::BodyExt::collect(respuesta.into_body()).await.unwrap().to_bytes();
    let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(json["error"], "csrf");
}

#[sqlx::test]
async fn limite_por_ip(pool: MySqlPool) {
    crear_usuario(&pool, "ana@empresa.com", CONTRASENA, Rol::Colaborador, false).await;
    let app = app_de_prueba(pool).await;
    let cuerpo = json!({"correo": "nadie@empresa.com", "contrasena": "otra-clave-123"});
    for _ in 0..10 {
        let (estado, _, _) = pedir_desde(&app, "10.0.0.9", "POST", "/api/auth/login", None, Some(cuerpo.clone())).await;
        assert_eq!(estado, StatusCode::UNAUTHORIZED);
    }
    let (estado, _, json) = pedir_desde(&app, "10.0.0.9", "POST", "/api/auth/login", None, Some(cuerpo.clone())).await;
    assert_eq!(estado, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(json["error"], "demasiados_intentos");
    let (estado, _, _) = pedir_desde(&app, "10.0.0.1", "POST", "/api/auth/login", None, Some(cuerpo)).await;
    assert_eq!(estado, StatusCode::UNAUTHORIZED);
}

#[sqlx::test]
async fn login_y_logout_quedan_auditados(pool: MySqlPool) {
    let id = crear_usuario(&pool, "ana@empresa.com", CONTRASENA, Rol::Colaborador, false).await;
    let app = app_de_prueba(pool.clone()).await;
    let (_, cookie) = login(&app, "ana@empresa.com", CONTRASENA).await;
    pedir(&app, "POST", "/api/auth/logout", cookie.as_deref(), None).await;
    for accion in ["login_exitoso", "logout"] {
        let (usuario_id, ip): (Option<u64>, Option<String>) =
            sqlx::query_as("SELECT usuario_id, ip FROM auditoria WHERE accion = ?")
                .bind(accion)
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(usuario_id, Some(id), "usuario de {accion}");
        assert_eq!(ip.as_deref(), Some("10.0.0.1"), "ip de {accion}");
    }
}

#[sqlx::test]
async fn admin_inicial_se_crea_una_sola_vez(pool: MySqlPool) {
    let config = Config {
        url_base_datos: String::new(),
        puerto: 8000,
        admin_inicial_correo: Some("Admin@Empresa.com".into()),
        admin_inicial_contrasena: Some(CONTRASENA.into()),
        cookie_segura: false,
        limite_login_por_minuto: 10,
    };
    crear_admin_inicial(&pool, &config).await.unwrap();
    crear_admin_inicial(&pool, &config).await.unwrap();
    let (cantidad,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM usuarios WHERE rol = 'admin'")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(cantidad, 1);
    let (correo, debe_cambiar): (String, bool) =
        sqlx::query_as("SELECT correo, debe_cambiar_contrasena FROM usuarios WHERE rol = 'admin'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(correo, "admin@empresa.com");
    assert!(debe_cambiar);
}

#[sqlx::test]
async fn admin_inicial_con_cedula_ocupada_no_falla_ni_inserta(pool: MySqlPool) {
    let id = crear_usuario(&pool, "v@e.com", CONTRASENA, Rol::Admin, false).await;
    sqlx::query("UPDATE usuarios SET cedula = 'ADMIN-0', activo = FALSE WHERE id = ?")
        .bind(id)
        .execute(&pool)
        .await
        .unwrap();
    let config = Config {
        url_base_datos: String::new(),
        puerto: 8000,
        admin_inicial_correo: Some("nuevo@empresa.com".into()),
        admin_inicial_contrasena: Some(CONTRASENA.into()),
        cookie_segura: false,
        limite_login_por_minuto: 10,
    };
    crear_admin_inicial(&pool, &config).await.unwrap();
    let (cantidad,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM usuarios").fetch_one(&pool).await.unwrap();
    assert_eq!(cantidad, 1);
}

#[sqlx::test]
async fn cuerpo_json_invalido_da_400_en_json(pool: MySqlPool) {
    let app = app_de_prueba(pool).await;
    let peticion = axum::http::Request::builder()
        .method("POST")
        .uri("/api/auth/login")
        .header("X-Gestio", "1")
        .header("Content-Type", "application/json")
        .body(axum::body::Body::from("{esto no es json"))
        .unwrap();
    let respuesta = tower::ServiceExt::oneshot(app.clone(), peticion).await.unwrap();
    assert_eq!(respuesta.status(), StatusCode::BAD_REQUEST);
    let bytes = http_body_util::BodyExt::collect(respuesta.into_body()).await.unwrap().to_bytes();
    let json: serde_json::Value = serde_json::from_slice(&bytes).expect("el error debe ser JSON");
    assert_eq!(json["error"], "cuerpo_invalido");
}

const CONTRASENA_NUEVA: &str = "otra-clave-segura-456";

/// Envía `POST /api/auth/cambiar-contrasena` con la cookie dada.
async fn cambiar_contrasena(
    app: &axum::Router,
    cookie: Option<&str>,
    actual: &str,
    nueva: &str,
) -> (StatusCode, serde_json::Value) {
    let (estado, _, json) = pedir(
        app,
        "POST",
        "/api/auth/cambiar-contrasena",
        cookie,
        Some(json!({"actual": actual, "nueva": nueva})),
    )
    .await;
    (estado, json)
}

#[sqlx::test]
async fn con_debe_cambiar_otras_rutas_dan_403(pool: MySqlPool) {
    crear_usuario(&pool, "admin@empresa.com", CONTRASENA, Rol::Admin, true).await;
    let app = app_de_prueba(pool).await;
    let (_, cookie) = login(&app, "admin@empresa.com", CONTRASENA).await;
    let (estado, _, json) = pedir(&app, "GET", "/api/usuarios", cookie.as_deref(), None).await;
    assert_eq!(estado, StatusCode::FORBIDDEN);
    assert_eq!(json["error"], "debe_cambiar_contrasena");
    let (estado, _, _) = pedir(&app, "GET", "/api/auth/yo", cookie.as_deref(), None).await;
    assert_eq!(estado, StatusCode::OK);
}

#[sqlx::test]
async fn cambiar_contrasena_libera_el_acceso(pool: MySqlPool) {
    crear_usuario(&pool, "admin@empresa.com", CONTRASENA, Rol::Admin, true).await;
    let app = app_de_prueba(pool.clone()).await;
    let (_, cookie) = login(&app, "admin@empresa.com", CONTRASENA).await;
    let (estado, _) = cambiar_contrasena(&app, cookie.as_deref(), CONTRASENA, CONTRASENA_NUEVA).await;
    assert_eq!(estado, StatusCode::NO_CONTENT);
    let (estado, _, _) = pedir(&app, "GET", "/api/usuarios", cookie.as_deref(), None).await;
    assert_eq!(estado, StatusCode::OK);
    let (estado, _) = intentar_login(&app, "admin@empresa.com", CONTRASENA_NUEVA).await;
    assert_eq!(estado, StatusCode::OK);
    let (estado, _) = intentar_login(&app, "admin@empresa.com", CONTRASENA).await;
    assert_eq!(estado, StatusCode::UNAUTHORIZED);
    let (accion, valor_anterior, valor_nuevo): (String, Option<String>, Option<String>) = sqlx::query_as(
        "SELECT accion, CAST(valor_anterior AS CHAR), CAST(valor_nuevo AS CHAR) FROM auditoria WHERE accion = 'contrasena_cambiada'",
    )
    .fetch_one(&pool)
    .await
    .expect("evento contrasena_cambiada auditado");
    assert_eq!(accion, "contrasena_cambiada");
    assert!(valor_anterior.is_none() && valor_nuevo.is_none());
}

#[sqlx::test]
async fn cambiar_con_actual_incorrecta_da_400(pool: MySqlPool) {
    crear_usuario(&pool, "ana@empresa.com", CONTRASENA, Rol::Colaborador, true).await;
    let app = app_de_prueba(pool).await;
    let (_, cookie) = login(&app, "ana@empresa.com", CONTRASENA).await;
    let (estado, json) = cambiar_contrasena(&app, cookie.as_deref(), "no-es-la-actual-1", CONTRASENA_NUEVA).await;
    assert_eq!(estado, StatusCode::BAD_REQUEST);
    assert_eq!(json["error"], "contrasena_actual_incorrecta");
}

#[sqlx::test]
async fn cambiar_a_contrasena_corta_da_400_debil(pool: MySqlPool) {
    crear_usuario(&pool, "ana@empresa.com", CONTRASENA, Rol::Colaborador, true).await;
    let app = app_de_prueba(pool).await;
    let (_, cookie) = login(&app, "ana@empresa.com", CONTRASENA).await;
    let (estado, json) = cambiar_contrasena(&app, cookie.as_deref(), CONTRASENA, "corta").await;
    assert_eq!(estado, StatusCode::BAD_REQUEST);
    assert_eq!(json["error"], "contrasena_debil");
}

#[sqlx::test]
async fn cambiar_a_la_misma_da_400_igual(pool: MySqlPool) {
    crear_usuario(&pool, "ana@empresa.com", CONTRASENA, Rol::Colaborador, true).await;
    let app = app_de_prueba(pool).await;
    let (_, cookie) = login(&app, "ana@empresa.com", CONTRASENA).await;
    let (estado, json) = cambiar_contrasena(&app, cookie.as_deref(), CONTRASENA, CONTRASENA).await;
    assert_eq!(estado, StatusCode::BAD_REQUEST);
    assert_eq!(json["error"], "contrasena_igual");
    assert_eq!(json["mensaje"], "La nueva contraseña debe ser distinta de la actual.");
}

#[sqlx::test]
async fn cambiar_cierra_las_otras_sesiones(pool: MySqlPool) {
    crear_usuario(&pool, "ana@empresa.com", CONTRASENA, Rol::Colaborador, true).await;
    let app = app_de_prueba(pool).await;
    let (_, cookie_a) = login(&app, "ana@empresa.com", CONTRASENA).await;
    let (_, cookie_b) = login(&app, "ana@empresa.com", CONTRASENA).await;
    let (estado, _) = cambiar_contrasena(&app, cookie_a.as_deref(), CONTRASENA, CONTRASENA_NUEVA).await;
    assert_eq!(estado, StatusCode::NO_CONTENT);
    let (estado, _, _) = pedir(&app, "GET", "/api/auth/yo", cookie_b.as_deref(), None).await;
    assert_eq!(estado, StatusCode::UNAUTHORIZED);
    let (estado, _, _) = pedir(&app, "GET", "/api/auth/yo", cookie_a.as_deref(), None).await;
    assert_eq!(estado, StatusCode::OK);
}

#[sqlx::test]
async fn logout_sigue_permitido_con_cambio_pendiente(pool: MySqlPool) {
    crear_usuario(&pool, "ana@empresa.com", CONTRASENA, Rol::Colaborador, true).await;
    let app = app_de_prueba(pool).await;
    let (_, cookie) = login(&app, "ana@empresa.com", CONTRASENA).await;
    let (estado, _, _) = pedir(&app, "POST", "/api/auth/logout", cookie.as_deref(), None).await;
    assert_eq!(estado, StatusCode::NO_CONTENT);
}

#[sqlx::test]
async fn admin_nunca_se_bloquea_por_fallos(pool: MySqlPool) {
    let id = crear_usuario(&pool, "admin@empresa.com", CONTRASENA, Rol::Admin, false).await;
    let app = app_de_prueba(pool.clone()).await;
    for _ in 0..6 {
        let (estado, json) = intentar_login(&app, "admin@empresa.com", "otra-clave-123").await;
        assert_eq!(estado, StatusCode::UNAUTHORIZED, "un admin nunca debe recibir 423");
        assert_eq!(json["error"], "credenciales_invalidas");
    }
    // Los intentos se cuentan y se auditan, pero `bloqueado` sigue en falso.
    assert_eq!(contadores(&pool, id).await, (6, false));
    let (fallidos,): (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM auditoria WHERE accion = 'login_fallido' AND usuario_id = ?")
            .bind(id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(fallidos, 6);
    let (bloqueos,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM auditoria WHERE accion = 'usuario_bloqueado'")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(bloqueos, 0);
    let (estado, _) = intentar_login(&app, "admin@empresa.com", CONTRASENA).await;
    assert_eq!(estado, StatusCode::OK);
}

/// Lee `valor_nuevo` de todos los `login_fallido` auditados.
async fn motivos_de_login_fallido(pool: &MySqlPool) -> Vec<serde_json::Value> {
    let filas: Vec<(Option<String>,)> =
        sqlx::query_as("SELECT CAST(valor_nuevo AS CHAR) FROM auditoria WHERE accion = 'login_fallido' ORDER BY id")
            .fetch_all(pool)
            .await
            .unwrap();
    filas.into_iter().map(|(texto,)| serde_json::from_str(&texto.expect("valor_nuevo")).unwrap()).collect()
}

#[sqlx::test]
async fn intento_sobre_cuenta_bloqueada_queda_auditado(pool: MySqlPool) {
    let id = crear_usuario(&pool, "ana@empresa.com", CONTRASENA, Rol::Colaborador, false).await;
    sqlx::query("UPDATE usuarios SET bloqueado = TRUE WHERE id = ?").bind(id).execute(&pool).await.unwrap();
    let app = app_de_prueba(pool.clone()).await;
    let (estado, json) = intentar_login(&app, "ana@empresa.com", CONTRASENA).await;
    assert_eq!(estado, StatusCode::LOCKED);
    assert_eq!(json["error"], "usuario_bloqueado");
    assert_eq!(
        motivos_de_login_fallido(&pool).await,
        vec![json!({"correo": "ana@empresa.com", "motivo": "bloqueado"})]
    );
}

#[sqlx::test]
async fn intento_sobre_cuenta_inactiva_queda_auditado(pool: MySqlPool) {
    let id = crear_usuario(&pool, "ana@empresa.com", CONTRASENA, Rol::Colaborador, false).await;
    sqlx::query("UPDATE usuarios SET activo = FALSE WHERE id = ?").bind(id).execute(&pool).await.unwrap();
    let app = app_de_prueba(pool.clone()).await;
    let (estado, json) = intentar_login(&app, "ana@empresa.com", CONTRASENA).await;
    assert_eq!(estado, StatusCode::UNAUTHORIZED);
    assert_eq!(json["error"], "credenciales_invalidas");
    assert_eq!(
        motivos_de_login_fallido(&pool).await,
        vec![json!({"correo": "ana@empresa.com", "motivo": "inactivo"})]
    );
}

#[sqlx::test]
async fn admin_inicial_con_correo_invalido_no_falla_ni_inserta(pool: MySqlPool) {
    let config = Config {
        url_base_datos: String::new(),
        puerto: 8000,
        admin_inicial_correo: Some("cambiar_esto".into()),
        admin_inicial_contrasena: Some(CONTRASENA.into()),
        cookie_segura: false,
        limite_login_por_minuto: 10,
    };
    crear_admin_inicial(&pool, &config).await.expect("un correo inválido no debe tumbar el arranque");
    let (cantidad,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM usuarios").fetch_one(&pool).await.unwrap();
    assert_eq!(cantidad, 0);
}

#[sqlx::test]
async fn login_exitoso_borra_sesiones_vencidas(pool: MySqlPool) {
    crear_usuario(&pool, "ana@empresa.com", CONTRASENA, Rol::Colaborador, false).await;
    crear_usuario(&pool, "luis@empresa.com", CONTRASENA, Rol::Colaborador, false).await;
    let app = app_de_prueba(pool.clone()).await;
    login(&app, "ana@empresa.com", CONTRASENA).await;
    sqlx::query("UPDATE sesiones SET ultima_actividad = UTC_TIMESTAMP(3) - INTERVAL 9 HOUR")
        .execute(&pool)
        .await
        .unwrap();
    // El login de otra persona limpia la sesión vencida de Ana (nadie más la habría borrado).
    login(&app, "luis@empresa.com", CONTRASENA).await;
    let (cantidad,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM sesiones").fetch_one(&pool).await.unwrap();
    assert_eq!(cantidad, 1);
}
