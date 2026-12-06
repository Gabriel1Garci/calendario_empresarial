//! Pruebas de la gestión de usuarios (Admin y RRHH): listar, crear, editar, activar, desactivar y desbloquear.
//! Patrón: pruebas de integración contra MariaDB real (`#[sqlx::test]`) llamando al router sin red.

mod comun;

use axum::http::StatusCode;
use gestio_api::roles::Rol;
use serde_json::{json, Value};
use sqlx::MySqlPool;

use comun::solicitudes::{departamento, pedir_vacaciones, persona_con_sesion};
use comun::{app_de_prueba, crear_usuario, login, pedir};

const CONTRASENA: &str = "clave-segura-123";

/// Crea un admin sin cambio de contraseña pendiente, inicia sesión y devuelve (id, cookie).
async fn admin_con_sesion(pool: &MySqlPool, app: &axum::Router) -> (u64, String) {
    let id = crear_usuario(pool, "admin@empresa.com", CONTRASENA, Rol::Admin, false).await;
    let (estado, cookie) = login(app, "admin@empresa.com", CONTRASENA).await;
    assert_eq!(estado, StatusCode::OK);
    (id, cookie.expect("cookie del admin"))
}

/// Cuerpo válido para crear un usuario; las pruebas cambian solo lo que necesitan.
fn cuerpo_nuevo(correo: &str, cedula: &str) -> Value {
    json!({
        "nombre": "Luis", "apellido": "Pérez", "cedula": cedula, "correo": correo,
        "rol": "colaborador", "contrasena_inicial": CONTRASENA
    })
}

/// Lee de la auditoría el último evento de esa acción: (valor_anterior, valor_nuevo, usuario_id).
async fn ultimo_evento(pool: &MySqlPool, accion: &str) -> (Option<Value>, Option<Value>, Option<u64>) {
    let (anterior, nuevo, actor): (Option<String>, Option<String>, Option<u64>) = sqlx::query_as(
        "SELECT CAST(valor_anterior AS CHAR), CAST(valor_nuevo AS CHAR), usuario_id \
         FROM auditoria WHERE accion = ? ORDER BY id DESC LIMIT 1",
    )
    .bind(accion)
    .fetch_one(pool)
    .await
    .expect("evento de auditoría");
    let convertir = |texto: Option<String>| texto.map(|t| serde_json::from_str(&t).unwrap());
    (convertir(anterior), convertir(nuevo), actor)
}

#[sqlx::test]
async fn solo_admin_puede_listar(pool: MySqlPool) {
    crear_usuario(&pool, "colab@empresa.com", CONTRASENA, Rol::Colaborador, false).await;
    let app = app_de_prueba(pool.clone()).await;
    let (_, cookie_colab) = login(&app, "colab@empresa.com", CONTRASENA).await;
    let (estado, _, json) = pedir(&app, "GET", "/api/usuarios", cookie_colab.as_deref(), None).await;
    assert_eq!(estado, StatusCode::FORBIDDEN);
    assert_eq!(json["error"], "prohibido");

    let (_, cookie_admin) = admin_con_sesion(&pool, &app).await;
    let (estado, _, json) = pedir(&app, "GET", "/api/usuarios", Some(&cookie_admin), None).await;
    assert_eq!(estado, StatusCode::OK);
    assert_eq!(json["usuarios"].as_array().unwrap().len(), 2);
    assert_eq!(json["total"], 2);
    assert_eq!(json["pagina"], 1);
    assert_eq!(json["total_paginas"], 1);
}

#[sqlx::test]
async fn listar_paginado_respeta_pagina_y_limite(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let (_, cookie) = admin_con_sesion(&pool, &app).await;
    for i in 1..=5 {
        crear_usuario(&pool, &format!("u{i}@empresa.com"), CONTRASENA, Rol::Colaborador, false).await;
    }

    let (estado, _, p1) = pedir(&app, "GET", "/api/usuarios?pagina=1&por_pagina=2", Some(&cookie), None).await;
    assert_eq!(estado, StatusCode::OK);
    assert_eq!(p1["usuarios"].as_array().unwrap().len(), 2);
    assert_eq!(p1["pagina"], 1);
    assert_eq!(p1["por_pagina"], 2);
    assert_eq!(p1["total"], 6);
    assert_eq!(p1["total_paginas"], 3);

    let (estado, _, p2) = pedir(&app, "GET", "/api/usuarios?pagina=2&por_pagina=2", Some(&cookie), None).await;
    assert_eq!(estado, StatusCode::OK);
    assert_eq!(p2["usuarios"].as_array().unwrap().len(), 2);
    assert_eq!(p2["pagina"], 2);
    assert_ne!(p1["usuarios"][0]["id"], p2["usuarios"][0]["id"]);

    let (estado, _, err) = pedir(&app, "GET", "/api/usuarios?pagina=0", Some(&cookie), None).await;
    assert_eq!(estado, StatusCode::BAD_REQUEST);
    assert_eq!(err["error"], "pagina_invalida");

    let (estado, _, err) = pedir(&app, "GET", "/api/usuarios?por_pagina=101", Some(&cookie), None).await;
    assert_eq!(estado, StatusCode::BAD_REQUEST);
    assert_eq!(err["error"], "por_pagina_invalido");
}

#[sqlx::test]
async fn crear_usuario_devuelve_201_sin_hash_y_debe_cambiar(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let (admin_id, cookie) = admin_con_sesion(&pool, &app).await;
    let (estado, _, json) =
        pedir(&app, "POST", "/api/usuarios", Some(&cookie), Some(cuerpo_nuevo("luis@x.com", "123"))).await;
    assert_eq!(estado, StatusCode::CREATED);
    assert_eq!(json["correo"], "luis@x.com");
    assert_eq!(json["debe_cambiar_contrasena"], true);
    assert!(json.get("hash_contrasena").is_none());
    let (_, nuevo, actor) = ultimo_evento(&pool, "usuario_creado").await;
    assert_eq!(nuevo.unwrap()["correo"], "luis@x.com");
    assert_eq!(actor, Some(admin_id));
}

#[sqlx::test]
async fn crear_con_correo_repetido_en_otra_forma_da_409(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let (_, cookie) = admin_con_sesion(&pool, &app).await;
    let (primero, _, _) =
        pedir(&app, "POST", "/api/usuarios", Some(&cookie), Some(cuerpo_nuevo("luis@x.com", "111"))).await;
    assert_eq!(primero, StatusCode::CREATED);
    let (estado, _, json) =
        pedir(&app, "POST", "/api/usuarios", Some(&cookie), Some(cuerpo_nuevo(" LUIS@x.com ", "222"))).await;
    assert_eq!(estado, StatusCode::CONFLICT);
    assert_eq!(json["error"], "correo_duplicado");
}

#[sqlx::test]
async fn crear_con_cedula_repetida_da_409(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let (_, cookie) = admin_con_sesion(&pool, &app).await;
    pedir(&app, "POST", "/api/usuarios", Some(&cookie), Some(cuerpo_nuevo("a@x.com", "111"))).await;
    let (estado, _, json) =
        pedir(&app, "POST", "/api/usuarios", Some(&cookie), Some(cuerpo_nuevo("b@x.com", "111"))).await;
    assert_eq!(estado, StatusCode::CONFLICT);
    assert_eq!(json["error"], "cedula_duplicada");
}

#[sqlx::test]
async fn crear_con_datos_invalidos_da_400(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let (_, cookie) = admin_con_sesion(&pool, &app).await;

    let mut cuerpo = cuerpo_nuevo("sin-arroba", "111");
    let (estado, _, json) = pedir(&app, "POST", "/api/usuarios", Some(&cookie), Some(cuerpo.clone())).await;
    assert_eq!(estado, StatusCode::BAD_REQUEST);
    assert_eq!(json["error"], "correo_invalido");

    cuerpo = cuerpo_nuevo("ok@x.com", "111");
    cuerpo["salario_mensual"] = json!(-1);
    let (estado, _, json) = pedir(&app, "POST", "/api/usuarios", Some(&cookie), Some(cuerpo)).await;
    assert_eq!(estado, StatusCode::BAD_REQUEST);
    assert_eq!(json["error"], "salario_invalido");

    cuerpo = cuerpo_nuevo("ok@x.com", "111");
    cuerpo["salario_mensual"] = json!("100.123");
    let (estado, _, json) = pedir(&app, "POST", "/api/usuarios", Some(&cookie), Some(cuerpo)).await;
    assert_eq!(estado, StatusCode::BAD_REQUEST);
    assert_eq!(json["error"], "salario_invalido");

    cuerpo = cuerpo_nuevo("ok@x.com", "111");
    cuerpo["contrasena_inicial"] = json!("corta");
    let (estado, _, json) = pedir(&app, "POST", "/api/usuarios", Some(&cookie), Some(cuerpo)).await;
    assert_eq!(estado, StatusCode::BAD_REQUEST);
    assert_eq!(json["error"], "contrasena_debil");
}

#[sqlx::test]
async fn editar_audita_solo_lo_que_cambio(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let (_, cookie) = admin_con_sesion(&pool, &app).await;
    let mut cuerpo = cuerpo_nuevo("luis@x.com", "111");
    cuerpo["apellido"] = json!("Viejo");
    let (_, _, creado) = pedir(&app, "POST", "/api/usuarios", Some(&cookie), Some(cuerpo)).await;
    let ruta = format!("/api/usuarios/{}", creado["id"]);

    let (estado, _, json) = pedir(&app, "PUT", &ruta, Some(&cookie), Some(json!({"apellido": "Nuevo"}))).await;
    assert_eq!(estado, StatusCode::OK);
    assert_eq!(json["apellido"], "Nuevo");
    let (anterior, nuevo, _) = ultimo_evento(&pool, "usuario_editado").await;
    assert_eq!(anterior.unwrap(), json!({"apellido": "Viejo"}));
    assert_eq!(nuevo.unwrap(), json!({"apellido": "Nuevo"}));

    // Repetir el mismo valor no cambia nada: 200 y sin evento nuevo.
    let (estado, _, _) = pedir(&app, "PUT", &ruta, Some(&cookie), Some(json!({"apellido": "Nuevo"}))).await;
    assert_eq!(estado, StatusCode::OK);
    let (cantidad,): (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM auditoria WHERE accion = 'usuario_editado'").fetch_one(&pool).await.unwrap();
    assert_eq!(cantidad, 1);
}

#[sqlx::test]
async fn desactivar_cierra_sus_sesiones(pool: MySqlPool) {
    crear_usuario(&pool, "ana@empresa.com", CONTRASENA, Rol::Colaborador, false).await;
    let app = app_de_prueba(pool.clone()).await;
    let (_, cookie_admin) = admin_con_sesion(&pool, &app).await;
    let (_, cookie_ana) = login(&app, "ana@empresa.com", CONTRASENA).await;
    let (_, _, lista) = pedir(&app, "GET", "/api/usuarios", Some(&cookie_admin), None).await;
    let id_ana = lista["usuarios"].as_array().unwrap().iter().find(|u| u["correo"] == "ana@empresa.com").unwrap()["id"].clone();

    let (estado, _, json) =
        pedir(&app, "POST", &format!("/api/usuarios/{id_ana}/desactivar"), Some(&cookie_admin), None).await;
    assert_eq!(estado, StatusCode::OK);
    assert_eq!(json["activo"], false);
    let (estado, _, _) = pedir(&app, "GET", "/api/auth/yo", cookie_ana.as_deref(), None).await;
    assert_eq!(estado, StatusCode::UNAUTHORIZED);
    let (estado, _) = login(&app, "ana@empresa.com", CONTRASENA).await;
    assert_eq!(estado, StatusCode::UNAUTHORIZED);
    // El extractor ya rechaza a un usuario inactivo, así que se comprueba directamente que las sesiones se borraron.
    let (sesiones,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM sesiones WHERE usuario_id = ?")
        .bind(id_ana.as_u64().unwrap())
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(sesiones, 0);
    ultimo_evento(&pool, "usuario_desactivado").await;

    let (estado, _, json) =
        pedir(&app, "POST", &format!("/api/usuarios/{id_ana}/activar"), Some(&cookie_admin), None).await;
    assert_eq!(estado, StatusCode::OK);
    assert_eq!(json["activo"], true);
    ultimo_evento(&pool, "usuario_activado").await;
}

#[sqlx::test]
async fn desbloquear_permite_entrar_de_nuevo(pool: MySqlPool) {
    let id_ana = crear_usuario(&pool, "ana@empresa.com", CONTRASENA, Rol::Colaborador, false).await;
    let app = app_de_prueba(pool.clone()).await;
    let (_, cookie_admin) = admin_con_sesion(&pool, &app).await;
    let mut ultimo = StatusCode::OK;
    for _ in 0..5 {
        ultimo = login(&app, "ana@empresa.com", "otra-clave-123").await.0;
    }
    assert_eq!(ultimo, StatusCode::LOCKED);

    let (estado, _, json) =
        pedir(&app, "POST", &format!("/api/usuarios/{id_ana}/desbloquear"), Some(&cookie_admin), None).await;
    assert_eq!(estado, StatusCode::OK);
    assert_eq!(json["bloqueado"], false);
    let (estado, _) = login(&app, "ana@empresa.com", CONTRASENA).await;
    assert_eq!(estado, StatusCode::OK);
    ultimo_evento(&pool, "usuario_desbloqueado").await;
}

#[sqlx::test]
async fn no_se_puede_dejar_sin_admin(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let (id, cookie) = admin_con_sesion(&pool, &app).await;
    let (estado, _, json) =
        pedir(&app, "POST", &format!("/api/usuarios/{id}/desactivar"), Some(&cookie), None).await;
    assert_eq!(estado, StatusCode::CONFLICT);
    assert_eq!(json["error"], "ultimo_admin");

    let (estado, _, json) =
        pedir(&app, "PUT", &format!("/api/usuarios/{id}"), Some(&cookie), Some(json!({"rol": "colaborador"}))).await;
    assert_eq!(estado, StatusCode::CONFLICT);
    assert_eq!(json["error"], "ultimo_admin");
}

#[sqlx::test]
async fn usuario_inexistente_da_404(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let (_, cookie) = admin_con_sesion(&pool, &app).await;
    for (metodo, ruta, cuerpo) in [
        ("PUT", "/api/usuarios/999999", Some(json!({"apellido": "X"}))),
        ("POST", "/api/usuarios/999999/desactivar", None),
        ("POST", "/api/usuarios/999999/activar", None),
        ("POST", "/api/usuarios/999999/desbloquear", None),
    ] {
        let (estado, _, json) = pedir(&app, metodo, ruta, Some(&cookie), cuerpo).await;
        assert_eq!(estado, StatusCode::NOT_FOUND, "{metodo} {ruta}");
        assert_eq!(json["error"], "no_encontrado");
    }
}

#[sqlx::test]
async fn admin_bloqueado_no_cuenta_como_otro_admin(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let (id, cookie) = admin_con_sesion(&pool, &app).await;
    let id_otro = crear_usuario(&pool, "otro@empresa.com", CONTRASENA, Rol::Admin, false).await;
    sqlx::query("UPDATE usuarios SET bloqueado = TRUE WHERE id = ?").bind(id_otro).execute(&pool).await.unwrap();
    let (estado, _, json) =
        pedir(&app, "POST", &format!("/api/usuarios/{id}/desactivar"), Some(&cookie), None).await;
    assert_eq!(estado, StatusCode::CONFLICT);
    assert_eq!(json["error"], "ultimo_admin");
}

#[sqlx::test]
async fn dos_admins_se_desactivan_a_la_vez_sin_deadlock(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let (id_a, cookie_a) = admin_con_sesion(&pool, &app).await;
    let id_b = crear_usuario(&pool, "otro@empresa.com", CONTRASENA, Rol::Admin, false).await;
    let (_, cookie_b) = login(&app, "otro@empresa.com", CONTRASENA).await;
    let cookie_b = cookie_b.unwrap();
    let ruta_a = format!("/api/usuarios/{id_a}/desactivar");
    let ruta_b = format!("/api/usuarios/{id_b}/desactivar");
    // A desactiva a B mientras B desactiva a A: debe ganar uno (200) y el otro fallar sin 500 por deadlock.
    let ((estado_1, _, _), (estado_2, _, _)) = tokio::join!(
        pedir(&app, "POST", &ruta_b, Some(&cookie_a), None),
        pedir(&app, "POST", &ruta_a, Some(&cookie_b), None),
    );
    // El perdedor recibe 409 si ya había pasado la autenticación, o 401 si la otra petición lo desactivó antes.
    let mut estados = [estado_1, estado_2];
    estados.sort();
    assert_eq!(estados[0], StatusCode::OK, "estados: {estados:?}");
    assert!(estados[1] == StatusCode::CONFLICT || estados[1] == StatusCode::UNAUTHORIZED, "estados: {estados:?}");
}

#[sqlx::test]
async fn id_no_numerico_da_400_json(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let (_, cookie) = admin_con_sesion(&pool, &app).await;
    let (estado, _, json) = pedir(&app, "PUT", "/api/usuarios/abc", Some(&cookie), Some(json!({"apellido": "X"}))).await;
    assert_eq!(estado, StatusCode::BAD_REQUEST);
    assert_eq!(json["error"], "ruta_invalida");
}

/// Crea un usuario del rol dado (sin cambio pendiente), inicia sesión y devuelve (id, cookie).
async fn usuario_con_sesion(pool: &MySqlPool, app: &axum::Router, correo: &str, rol: Rol) -> (u64, String) {
    let id = crear_usuario(pool, correo, CONTRASENA, rol, false).await;
    let (estado, cookie) = login(app, correo, CONTRASENA).await;
    assert_eq!(estado, StatusCode::OK);
    (id, cookie.expect("cookie de sesión"))
}

const TEMPORAL: &str = "temporal-segura-789";

/// Envía `POST /api/usuarios/{id}/contrasena-temporal`.
async fn asignar_temporal(app: &axum::Router, cookie: Option<&str>, id: u64, contrasena: &str) -> (StatusCode, Value) {
    let ruta = format!("/api/usuarios/{id}/contrasena-temporal");
    let (estado, _, json) = pedir(app, "POST", &ruta, cookie, Some(json!({"contrasena_temporal": contrasena}))).await;
    (estado, json)
}

#[sqlx::test]
async fn rrhh_asigna_contrasena_temporal_a_un_colaborador(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let (rrhh_id, cookie_rrhh) = usuario_con_sesion(&pool, &app, "rrhh@empresa.com", Rol::Rrhh).await;
    let (colab_id, cookie_colab) = usuario_con_sesion(&pool, &app, "colab@empresa.com", Rol::Colaborador).await;
    sqlx::query("UPDATE usuarios SET bloqueado = TRUE, intentos_fallidos = 5 WHERE id = ?")
        .bind(colab_id)
        .execute(&pool)
        .await
        .unwrap();

    let (estado, json) = asignar_temporal(&app, Some(&cookie_rrhh), colab_id, TEMPORAL).await;
    assert_eq!(estado, StatusCode::OK);
    assert_eq!(json["id"], colab_id);
    assert_eq!(json["debe_cambiar_contrasena"], true);
    assert_eq!(json["bloqueado"], false);
    assert!(json.get("hash_contrasena").is_none());

    let (intentos, bloqueado): (i32, bool) = sqlx::query_as("SELECT intentos_fallidos, bloqueado FROM usuarios WHERE id = ?")
        .bind(colab_id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!((intentos, bloqueado), (0, false));
    // Todas las sesiones del destinatario mueren.
    let (estado, _, _) = pedir(&app, "GET", "/api/auth/yo", Some(&cookie_colab), None).await;
    assert_eq!(estado, StatusCode::UNAUTHORIZED);
    // La vieja ya no sirve, la temporal sí y obliga a cambiarla.
    let (estado, _) = login(&app, "colab@empresa.com", CONTRASENA).await;
    assert_eq!(estado, StatusCode::UNAUTHORIZED);
    let (estado, cookie_nueva) = login(&app, "colab@empresa.com", TEMPORAL).await;
    assert_eq!(estado, StatusCode::OK);
    let (_, _, yo) = pedir(&app, "GET", "/api/auth/yo", cookie_nueva.as_deref(), None).await;
    assert_eq!(yo["debe_cambiar_contrasena"], true);

    let (anterior, nuevo, actor) = ultimo_evento(&pool, "contrasena_temporal_asignada").await;
    assert_eq!((anterior, nuevo, actor), (None, None, Some(rrhh_id)));
    let (entidad, entidad_id, ip): (String, Option<String>, Option<String>) =
        sqlx::query_as("SELECT entidad, entidad_id, ip FROM auditoria WHERE accion = 'contrasena_temporal_asignada'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!((entidad.as_str(), entidad_id), ("usuario", Some(colab_id.to_string())));
    assert_eq!(ip.as_deref(), Some("10.0.0.1"));
    // Ninguna fila de auditoría guarda la contraseña.
    let (con_clave,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM auditoria \
         WHERE CONCAT_WS(' ', accion, CAST(valor_anterior AS CHAR), CAST(valor_nuevo AS CHAR)) LIKE ?",
    )
    .bind(format!("%{TEMPORAL}%"))
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(con_clave, 0);
}

#[sqlx::test]
async fn rrhh_puede_con_supervisor_y_gerencia_pero_no_con_admin_ni_rrhh(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let (rrhh_id, cookie) = usuario_con_sesion(&pool, &app, "rrhh@empresa.com", Rol::Rrhh).await;
    let casos = [
        ("sup@empresa.com", Rol::Supervisor, StatusCode::OK),
        ("ger@empresa.com", Rol::Gerencia, StatusCode::OK),
        // Para RRHH el admin no existe.
        ("adm@empresa.com", Rol::Admin, StatusCode::NOT_FOUND),
        ("otro@empresa.com", Rol::Rrhh, StatusCode::FORBIDDEN),
    ];
    for (correo, rol, esperado) in casos {
        let id = crear_usuario(&pool, correo, CONTRASENA, rol, false).await;
        let (estado, json) = asignar_temporal(&app, Some(&cookie), id, TEMPORAL).await;
        assert_eq!(estado, esperado, "rrhh sobre {rol:?}");
        if esperado == StatusCode::FORBIDDEN {
            assert_eq!(json["error"], "prohibido");
        }
    }
    let (estado, _) = asignar_temporal(&app, Some(&cookie), rrhh_id, TEMPORAL).await;
    assert_eq!(estado, StatusCode::FORBIDDEN, "nadie se asigna a sí mismo");
}

#[sqlx::test]
async fn admin_asigna_a_cualquiera_menos_a_si_mismo(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let (admin_id, cookie) = admin_con_sesion(&pool, &app).await;
    let casos = [
        ("rrhh@empresa.com", Rol::Rrhh, StatusCode::OK),
        ("colab@empresa.com", Rol::Colaborador, StatusCode::OK),
        ("sup@empresa.com", Rol::Supervisor, StatusCode::OK),
        ("ger@empresa.com", Rol::Gerencia, StatusCode::OK),
    ];
    for (correo, rol, esperado) in casos {
        let id = crear_usuario(&pool, correo, CONTRASENA, rol, false).await;
        let (estado, _) = asignar_temporal(&app, Some(&cookie), id, TEMPORAL).await;
        assert_eq!(estado, esperado, "admin sobre {rol:?}");
    }
    let (estado, _) = asignar_temporal(&app, Some(&cookie), admin_id, TEMPORAL).await;
    assert_eq!(estado, StatusCode::FORBIDDEN, "nadie se asigna a sí mismo");
}

#[sqlx::test]
async fn admin_asigna_temporal_a_supervisor_creado_por_rrhh(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let (_, cookie_admin) = admin_con_sesion(&pool, &app).await;
    let (_, cookie_rrhh) = usuario_con_sesion(&pool, &app, "rrhh@empresa.com", Rol::Rrhh).await;
    let (estado, _, creado) = pedir(
        &app,
        "POST",
        "/api/usuarios",
        Some(&cookie_rrhh),
        Some(json!({
            "nombre": "Sara", "apellido": "Prueba", "cedula": "8-123-456", "correo": "sup@empresa.com",
            "rol": "supervisor", "contrasena_inicial": CONTRASENA
        })),
    )
    .await;
    assert_eq!(estado, StatusCode::CREATED, "{creado}");
    let sup_id = creado["id"].as_u64().expect("id del supervisor");

    let (estado, json) = asignar_temporal(&app, Some(&cookie_admin), sup_id, TEMPORAL).await;
    assert_eq!(estado, StatusCode::OK);
    assert_eq!(json["debe_cambiar_contrasena"], true);

    let (estado, cookie) = login(&app, "sup@empresa.com", TEMPORAL).await;
    assert_eq!(estado, StatusCode::OK);
    let (_, _, yo) = pedir(&app, "GET", "/api/auth/yo", cookie.as_deref(), None).await;
    assert_eq!(yo["debe_cambiar_contrasena"], true);
}

#[sqlx::test]
async fn contrasena_temporal_errores_401_403_404_400(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let objetivo = crear_usuario(&pool, "colab@empresa.com", CONTRASENA, Rol::Colaborador, false).await;
    let (estado, _) = asignar_temporal(&app, None, objetivo, TEMPORAL).await;
    assert_eq!(estado, StatusCode::UNAUTHORIZED);
    let (_, cookie_colab) = usuario_con_sesion(&pool, &app, "otro@empresa.com", Rol::Colaborador).await;
    let (estado, _) = asignar_temporal(&app, Some(&cookie_colab), objetivo, TEMPORAL).await;
    assert_eq!(estado, StatusCode::FORBIDDEN);
    let (_, cookie_rrhh) = usuario_con_sesion(&pool, &app, "rrhh@empresa.com", Rol::Rrhh).await;
    let (estado, json) = asignar_temporal(&app, Some(&cookie_rrhh), 999_999, TEMPORAL).await;
    assert_eq!(estado, StatusCode::NOT_FOUND);
    assert_eq!(json["error"], "no_encontrado");
    let (estado, json) = asignar_temporal(&app, Some(&cookie_rrhh), objetivo, "corta").await;
    assert_eq!(estado, StatusCode::BAD_REQUEST);
    assert_eq!(json["error"], "contrasena_debil");
}

/// Las 7 rutas de `/api/usuarios*` con un cuerpo válido: (método, ruta, cuerpo, respuesta para RRHH).
fn rutas_de_usuarios(objetivo: u64) -> Vec<(&'static str, String, Option<Value>, StatusCode)> {
    vec![
        ("GET", "/api/usuarios".into(), None, StatusCode::OK),
        ("POST", "/api/usuarios".into(), Some(cuerpo_nuevo("nuevo@x.com", "900")), StatusCode::CREATED),
        ("PUT", format!("/api/usuarios/{objetivo}"), Some(json!({"apellido": "Otro"})), StatusCode::OK),
        ("POST", format!("/api/usuarios/{objetivo}/desactivar"), None, StatusCode::OK),
        ("POST", format!("/api/usuarios/{objetivo}/activar"), None, StatusCode::OK),
        ("POST", format!("/api/usuarios/{objetivo}/desbloquear"), None, StatusCode::OK),
        (
            "POST",
            format!("/api/usuarios/{objetivo}/contrasena-temporal"),
            Some(json!({"contrasena_temporal": TEMPORAL})),
            StatusCode::OK,
        ),
    ]
}

#[sqlx::test]
async fn colaborador_supervisor_y_gerencia_reciben_403_en_las_7_rutas(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let objetivo = crear_usuario(&pool, "objetivo@empresa.com", CONTRASENA, Rol::Colaborador, false).await;
    for (correo, rol) in [
        ("colab@empresa.com", Rol::Colaborador),
        ("sup@empresa.com", Rol::Supervisor),
        ("ger@empresa.com", Rol::Gerencia),
    ] {
        let (_, cookie) = usuario_con_sesion(&pool, &app, correo, rol).await;
        for (metodo, ruta, cuerpo, _) in rutas_de_usuarios(objetivo) {
            let (estado, _, json) = pedir(&app, metodo, &ruta, Some(&cookie), cuerpo).await;
            assert_eq!(estado, StatusCode::FORBIDDEN, "{rol:?} {metodo} {ruta}");
            assert_eq!(json["error"], "prohibido", "{rol:?} {metodo} {ruta}");
        }
    }
}

#[sqlx::test]
async fn rrhh_usa_las_7_rutas_sobre_un_colaborador(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let objetivo = crear_usuario(&pool, "objetivo@empresa.com", CONTRASENA, Rol::Colaborador, false).await;
    let (_, cookie) = usuario_con_sesion(&pool, &app, "rrhh@empresa.com", Rol::Rrhh).await;
    for (metodo, ruta, cuerpo, esperado) in rutas_de_usuarios(objetivo) {
        let (estado, _, _) = pedir(&app, metodo, &ruta, Some(&cookie), cuerpo).await;
        assert_eq!(estado, esperado, "{metodo} {ruta}");
    }
}

/// Crea un departamento directo en la base y devuelve su id.
async fn crear_departamento(pool: &MySqlPool, nombre: &str) -> u64 {
    sqlx::query("INSERT INTO departamentos (nombre, creado_en, actualizado_en) VALUES (?, UTC_TIMESTAMP(3), UTC_TIMESTAMP(3))")
        .bind(nombre)
        .execute(pool)
        .await
        .expect("crear departamento")
        .last_insert_id()
}

/// Crea un supervisor que lidera un departamento nuevo y devuelve (supervisor_id, departamento_id).
async fn supervisor_con_departamento(pool: &MySqlPool) -> (u64, u64) {
    let supervisor = crear_usuario(pool, "sup@empresa.com", CONTRASENA, Rol::Supervisor, false).await;
    let departamento = crear_departamento(pool, "Ventas").await;
    sqlx::query("UPDATE usuarios SET departamento_id = ? WHERE id = ?")
        .bind(departamento)
        .bind(supervisor)
        .execute(pool)
        .await
        .expect("ubicar supervisor");
    sqlx::query("UPDATE departamentos SET supervisor_id = ? WHERE id = ?")
        .bind(supervisor)
        .bind(departamento)
        .execute(pool)
        .await
        .expect("asignar supervisor");
    (supervisor, departamento)
}

/// Comprueba que el departamento quedó sin supervisor y que se auditó `supervisor_quitado`.
async fn verificar_supervisor_quitado(pool: &MySqlPool, supervisor: u64, departamento: u64, admin: u64) {
    let (supervisor_actual,): (Option<u64>,) = sqlx::query_as("SELECT supervisor_id FROM departamentos WHERE id = ?")
        .bind(departamento)
        .fetch_one(pool)
        .await
        .unwrap();
    assert_eq!(supervisor_actual, None);
    let (anterior, nuevo, actor) = ultimo_evento(pool, "supervisor_quitado").await;
    assert_eq!(anterior.unwrap()["supervisor_id"], supervisor);
    assert_eq!(nuevo.unwrap()["supervisor_id"], Value::Null);
    assert_eq!(actor, Some(admin));
    let (entidad, entidad_id): (String, Option<String>) =
        sqlx::query_as("SELECT entidad, entidad_id FROM auditoria WHERE accion = 'supervisor_quitado' LIMIT 1")
            .fetch_one(pool)
            .await
            .unwrap();
    assert_eq!(entidad, "departamento");
    assert_eq!(entidad_id, Some(departamento.to_string()));
}

#[sqlx::test]
async fn admin_asigna_y_quita_departamento(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let (_, cookie) = admin_con_sesion(&pool, &app).await;
    let ventas = crear_departamento(&pool, "Ventas").await;
    let usuario = crear_usuario(&pool, "luis@x.com", CONTRASENA, Rol::Colaborador, false).await;
    let ruta = format!("/api/usuarios/{usuario}");

    let (estado, _, json) = pedir(&app, "PUT", &ruta, Some(&cookie), Some(json!({"departamento_id": ventas}))).await;
    assert_eq!(estado, StatusCode::OK);
    assert_eq!(json["departamento_id"], ventas);

    let (estado, _, json) = pedir(&app, "PUT", &ruta, Some(&cookie), Some(json!({"nombre": "Luis"}))).await;
    assert_eq!(estado, StatusCode::OK);
    assert_eq!(json["departamento_id"], ventas);

    let (estado, _, json) = pedir(&app, "PUT", &ruta, Some(&cookie), Some(json!({"departamento_id": null}))).await;
    assert_eq!(estado, StatusCode::OK);
    assert_eq!(json["departamento_id"], Value::Null);
}

#[sqlx::test]
async fn departamento_inexistente_da_400(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let (_, cookie) = admin_con_sesion(&pool, &app).await;
    let mut cuerpo = cuerpo_nuevo("luis@x.com", "123");
    cuerpo["departamento_id"] = json!(9999);
    let (estado, _, json) = pedir(&app, "POST", "/api/usuarios", Some(&cookie), Some(cuerpo)).await;
    assert_eq!(estado, StatusCode::BAD_REQUEST);
    assert_eq!(json["error"], "departamento_inexistente");

    let usuario = crear_usuario(&pool, "otro@x.com", CONTRASENA, Rol::Colaborador, false).await;
    let ruta = format!("/api/usuarios/{usuario}");
    let (estado, _, json) = pedir(&app, "PUT", &ruta, Some(&cookie), Some(json!({"departamento_id": 9999}))).await;
    assert_eq!(estado, StatusCode::BAD_REQUEST);
    assert_eq!(json["error"], "departamento_inexistente");
}

#[sqlx::test]
async fn supervisor_que_cambia_de_departamento_deja_el_suyo_sin_supervisor(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let (admin, cookie) = admin_con_sesion(&pool, &app).await;
    let (supervisor, departamento) = supervisor_con_departamento(&pool).await;
    let otro = crear_departamento(&pool, "Compras").await;
    let ruta = format!("/api/usuarios/{supervisor}");
    let (estado, _, _) = pedir(&app, "PUT", &ruta, Some(&cookie), Some(json!({"departamento_id": otro}))).await;
    assert_eq!(estado, StatusCode::OK);
    verificar_supervisor_quitado(&pool, supervisor, departamento, admin).await;
}

#[sqlx::test]
async fn supervisor_que_cambia_de_rol_deja_su_departamento_sin_supervisor(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let (admin, cookie) = admin_con_sesion(&pool, &app).await;
    let (supervisor, departamento) = supervisor_con_departamento(&pool).await;
    let ruta = format!("/api/usuarios/{supervisor}");
    let (estado, _, _) = pedir(&app, "PUT", &ruta, Some(&cookie), Some(json!({"rol": "colaborador"}))).await;
    assert_eq!(estado, StatusCode::OK);
    verificar_supervisor_quitado(&pool, supervisor, departamento, admin).await;
}

#[sqlx::test]
async fn supervisor_desactivado_deja_su_departamento_sin_supervisor(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let (admin, cookie) = admin_con_sesion(&pool, &app).await;
    let (supervisor, departamento) = supervisor_con_departamento(&pool).await;
    let ruta = format!("/api/usuarios/{supervisor}/desactivar");
    let (estado, _, _) = pedir(&app, "POST", &ruta, Some(&cookie), None).await;
    assert_eq!(estado, StatusCode::OK);
    verificar_supervisor_quitado(&pool, supervisor, departamento, admin).await;
}

/// Cuenta los eventos `supervisor_quitado` de la auditoría.
async fn contar_supervisor_quitado(pool: &MySqlPool) -> i64 {
    let (total,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM auditoria WHERE accion = 'supervisor_quitado'")
        .fetch_one(pool)
        .await
        .unwrap();
    total
}

#[sqlx::test]
async fn supervisor_editado_sin_cambiar_departamento_ni_rol_sigue_siendo_supervisor(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let (_, cookie) = admin_con_sesion(&pool, &app).await;
    let (supervisor, departamento) = supervisor_con_departamento(&pool).await;
    let ruta = format!("/api/usuarios/{supervisor}");
    let cuerpo = json!({"nombre": "Marta", "departamento_id": departamento});
    let (estado, _, _) = pedir(&app, "PUT", &ruta, Some(&cookie), Some(cuerpo)).await;
    assert_eq!(estado, StatusCode::OK);
    let (actual,): (Option<u64>,) = sqlx::query_as("SELECT supervisor_id FROM departamentos WHERE id = ?")
        .bind(departamento)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(actual, Some(supervisor));
    assert_eq!(contar_supervisor_quitado(&pool).await, 0);
}

#[sqlx::test]
async fn desactivar_a_quien_no_es_supervisor_no_emite_supervisor_quitado(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let (_, cookie) = admin_con_sesion(&pool, &app).await;
    let usuario = crear_usuario(&pool, "luis@x.com", CONTRASENA, Rol::Colaborador, false).await;
    let ruta = format!("/api/usuarios/{usuario}/desactivar");
    let (estado, _, _) = pedir(&app, "POST", &ruta, Some(&cookie), None).await;
    assert_eq!(estado, StatusCode::OK);
    assert_eq!(contar_supervisor_quitado(&pool).await, 0);
}

#[sqlx::test]
async fn pagina_no_numerica_da_400_json(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let (_, cookie) = admin_con_sesion(&pool, &app).await;
    let (estado, _, json) = pedir(&app, "GET", "/api/usuarios?pagina=abc", Some(&cookie), None).await;
    assert_eq!(estado, StatusCode::BAD_REQUEST);
    assert_eq!(json["error"], "consulta_invalida");
}

#[sqlx::test]
async fn cambiar_de_departamento_devuelve_las_pendientes(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let (admin, cookie_admin) = admin_con_sesion(&pool, &app).await;
    let (_, cookie_rrhh) = persona_con_sesion(&pool, &app, "rrhh@empresa.com", Rol::Rrhh, None).await;
    let origen = departamento(&pool, "Ventas", None, 2, 2).await;
    let destino = departamento(&pool, "Soporte", None, 2, 2).await;
    let (persona, cookie) = persona_con_sesion(&pool, &app, "col@empresa.com", Rol::Colaborador, Some(origen)).await;
    let (_, aprobada) = pedir_vacaciones(&app, &cookie, "2027-03-01", "2027-03-01").await;
    let aprobada = aprobada["id"].as_u64().unwrap();
    let ruta = format!("/api/solicitudes/{aprobada}/aprobar-rrhh");
    let (estado, _, _) = pedir(&app, "POST", &ruta, Some(&cookie_rrhh), Some(json!({}))).await;
    assert_eq!(estado, StatusCode::OK);
    let (_, pendiente) = pedir_vacaciones(&app, &cookie, "2027-03-03", "2027-03-03").await;
    let pendiente = pendiente["id"].as_u64().unwrap();

    let ruta = format!("/api/usuarios/{persona}");
    let (estado, _, _) = pedir(&app, "PUT", &ruta, Some(&cookie_admin), Some(json!({"departamento_id": destino}))).await;
    assert_eq!(estado, StatusCode::OK);

    let leer = |id: u64| {
        let pool = pool.clone();
        async move {
            sqlx::query_as::<_, (String, Option<String>, u64)>(
                "SELECT estado, mensaje_devolucion, departamento_id FROM solicitudes WHERE id = ?",
            )
            .bind(id)
            .fetch_one(&pool)
            .await
            .unwrap()
        }
    };
    let (estado, mensaje, dep) = leer(pendiente).await;
    assert_eq!(estado, "devuelta");
    assert_eq!(mensaje.as_deref(), Some("Cambiaste de departamento; vuelve a enviarla."));
    assert_eq!(dep, origen);
    let (estado, mensaje, dep) = leer(aprobada).await;
    assert_eq!((estado.as_str(), mensaje, dep), ("aprobada", None, origen));
    let (nuevo, actor) = comun::solicitudes::ultimo_evento(&pool, "solicitud_devuelta").await;
    assert_eq!(actor, Some(admin));
    assert_eq!(nuevo.unwrap()["estado"], "devuelta");
    let (total,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM auditoria WHERE accion = 'solicitud_devuelta'")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(total, 1);
}

// ---------- RRHH gestiona usuarios (docs/superpowers/specs/2026-11-29-usuarios-rrhh-design.md) ----------

/// Cuenta los eventos de auditoría con esa acción.
async fn contar_eventos(pool: &MySqlPool, accion: &str) -> i64 {
    let (total,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM auditoria WHERE accion = ?")
        .bind(accion)
        .fetch_one(pool)
        .await
        .unwrap();
    total
}

/// Rol guardado en la base.
async fn rol_de(pool: &MySqlPool, id: u64) -> String {
    let (rol,): (String,) =
        sqlx::query_as("SELECT CAST(rol AS CHAR) FROM usuarios WHERE id = ?").bind(id).fetch_one(pool).await.unwrap();
    rol
}

/// Envía `PUT /api/usuarios/{id}`.
async fn editar(app: &axum::Router, cookie: &str, id: u64, cambios: Value) -> (StatusCode, Value) {
    let (estado, _, json) = pedir(app, "PUT", &format!("/api/usuarios/{id}"), Some(cookie), Some(cambios)).await;
    (estado, json)
}

/// Las 4 acciones de gestión sobre un usuario existente.
fn acciones_de_gestion(id: u64) -> Vec<(&'static str, String, Option<Value>)> {
    vec![
        ("PUT", format!("/api/usuarios/{id}"), Some(json!({"apellido": "Otro"}))),
        ("POST", format!("/api/usuarios/{id}/desactivar"), None),
        ("POST", format!("/api/usuarios/{id}/activar"), None),
        ("POST", format!("/api/usuarios/{id}/desbloquear"), None),
    ]
}

#[sqlx::test]
async fn rrhh_no_ve_al_admin_en_la_lista(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let (admin_id, cookie_admin) = admin_con_sesion(&pool, &app).await;
    let (rrhh_id, cookie) = usuario_con_sesion(&pool, &app, "rrhh@empresa.com", Rol::Rrhh).await;
    let ana = crear_usuario(&pool, "ana@empresa.com", CONTRASENA, Rol::Colaborador, false).await;
    let zoe = crear_usuario(&pool, "zoe@empresa.com", CONTRASENA, Rol::Colaborador, false).await;
    // El admin queda en medio del orden alfabético: así se nota si la página se filtra después de cortarla.
    for (id, nombre) in [(ana, "Ana"), (admin_id, "Beto"), (rrhh_id, "Carla"), (zoe, "Zoe")] {
        sqlx::query("UPDATE usuarios SET nombre = ?, apellido = 'Prueba' WHERE id = ?")
            .bind(nombre)
            .bind(id)
            .execute(&pool)
            .await
            .unwrap();
    }
    let ids = |json: &Value| -> Vec<u64> {
        json["usuarios"].as_array().unwrap().iter().map(|u| u["id"].as_u64().unwrap()).collect()
    };

    let (_, _, p1) = pedir(&app, "GET", "/api/usuarios?pagina=1&por_pagina=2", Some(&cookie), None).await;
    assert_eq!(ids(&p1), vec![ana, rrhh_id]);
    assert_eq!((&p1["total"], &p1["total_paginas"]), (&json!(3), &json!(2)));
    let (_, _, p2) = pedir(&app, "GET", "/api/usuarios?pagina=2&por_pagina=2", Some(&cookie), None).await;
    assert_eq!(ids(&p2), vec![zoe]);

    let (_, _, todos) = pedir(&app, "GET", "/api/usuarios", Some(&cookie_admin), None).await;
    assert_eq!(ids(&todos), vec![ana, admin_id, rrhh_id, zoe]);
    assert_eq!(todos["total"], 4);
}

#[sqlx::test]
async fn rrhh_sobre_el_admin_da_404_en_todas(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let (admin_id, _) = admin_con_sesion(&pool, &app).await;
    let (_, cookie) = usuario_con_sesion(&pool, &app, "rrhh@empresa.com", Rol::Rrhh).await;
    // La respuesta es idéntica a la de un id que no existe: no revela que ahí hay un admin.
    for (real, falsa) in acciones_de_gestion(admin_id).into_iter().zip(acciones_de_gestion(999_999)) {
        let (estado, _, cuerpo) = pedir(&app, real.0, &real.1, Some(&cookie), real.2).await;
        let (estado_falso, _, cuerpo_falso) = pedir(&app, falsa.0, &falsa.1, Some(&cookie), falsa.2).await;
        assert_eq!(estado, StatusCode::NOT_FOUND, "{} {}", real.0, real.1);
        assert_eq!((estado, cuerpo), (estado_falso, cuerpo_falso), "{} {}", real.0, real.1);
    }
    let temporal = asignar_temporal(&app, Some(&cookie), admin_id, TEMPORAL).await;
    assert_eq!(temporal.0, StatusCode::NOT_FOUND);
    assert_eq!(temporal, asignar_temporal(&app, Some(&cookie), 999_999, TEMPORAL).await);
    for accion in ["usuario_editado", "usuario_desactivado", "usuario_activado", "usuario_desbloqueado"] {
        assert_eq!(contar_eventos(&pool, accion).await, 0, "{accion}");
    }
}

#[sqlx::test]
async fn rrhh_crea_usuarios_de_los_tres_roles(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let (rrhh_id, cookie) = usuario_con_sesion(&pool, &app, "rrhh@empresa.com", Rol::Rrhh).await;
    for rol in ["colaborador", "supervisor", "gerencia"] {
        let mut cuerpo = cuerpo_nuevo(&format!("{rol}@x.com"), rol);
        cuerpo["rol"] = json!(rol);
        let (estado, _, json) = pedir(&app, "POST", "/api/usuarios", Some(&cookie), Some(cuerpo)).await;
        assert_eq!(estado, StatusCode::CREATED, "{rol}");
        assert_eq!(json["rol"], rol);
        assert_eq!(json["debe_cambiar_contrasena"], true);
        let (_, nuevo, actor) = ultimo_evento(&pool, "usuario_creado").await;
        assert_eq!(nuevo.unwrap()["rol"], rol);
        assert_eq!(actor, Some(rrhh_id));
    }
}

#[sqlx::test]
async fn rrhh_no_crea_rrhh_ni_admin(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let (_, cookie) = usuario_con_sesion(&pool, &app, "rrhh@empresa.com", Rol::Rrhh).await;
    for rol in ["rrhh", "admin"] {
        let mut cuerpo = cuerpo_nuevo("nuevo@x.com", "900");
        cuerpo["rol"] = json!(rol);
        let (estado, _, json) = pedir(&app, "POST", "/api/usuarios", Some(&cookie), Some(cuerpo)).await;
        assert_eq!(estado, StatusCode::FORBIDDEN, "{rol}");
        assert_eq!(json["error"], "prohibido");
    }
    let (total,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM usuarios").fetch_one(&pool).await.unwrap();
    assert_eq!(total, 1);
    assert_eq!(contar_eventos(&pool, "usuario_creado").await, 0);
}

#[sqlx::test]
async fn rrhh_edita_activa_desactiva_y_desbloquea(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let (rrhh_id, cookie) = usuario_con_sesion(&pool, &app, "rrhh@empresa.com", Rol::Rrhh).await;
    let (id, cookie_colab) = usuario_con_sesion(&pool, &app, "colab@empresa.com", Rol::Colaborador).await;

    let (estado, json) = editar(&app, &cookie, id, json!({"apellido": "Nuevo", "cedula": "8-1-1"})).await;
    assert_eq!(estado, StatusCode::OK);
    assert_eq!((&json["apellido"], &json["cedula"]), (&json!("Nuevo"), &json!("8-1-1")));
    assert_eq!(ultimo_evento(&pool, "usuario_editado").await.2, Some(rrhh_id));

    let (estado, _, json) = pedir(&app, "POST", &format!("/api/usuarios/{id}/desactivar"), Some(&cookie), None).await;
    assert_eq!((estado, &json["activo"]), (StatusCode::OK, &json!(false)));
    let (estado, _, _) = pedir(&app, "GET", "/api/auth/yo", Some(&cookie_colab), None).await;
    assert_eq!(estado, StatusCode::UNAUTHORIZED);
    let (estado, _, json) = pedir(&app, "POST", &format!("/api/usuarios/{id}/activar"), Some(&cookie), None).await;
    assert_eq!((estado, &json["activo"]), (StatusCode::OK, &json!(true)));

    sqlx::query("UPDATE usuarios SET bloqueado = TRUE WHERE id = ?").bind(id).execute(&pool).await.unwrap();
    let (estado, _, json) = pedir(&app, "POST", &format!("/api/usuarios/{id}/desbloquear"), Some(&cookie), None).await;
    assert_eq!((estado, &json["bloqueado"]), (StatusCode::OK, &json!(false)));
    for accion in ["usuario_desactivado", "usuario_activado", "usuario_desbloqueado"] {
        assert_eq!(ultimo_evento(&pool, accion).await.2, Some(rrhh_id), "{accion}");
    }
}

#[sqlx::test]
async fn rrhh_cambia_el_rol_entre_los_tres(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let (_, cookie) = usuario_con_sesion(&pool, &app, "rrhh@empresa.com", Rol::Rrhh).await;
    let id = crear_usuario(&pool, "colab@empresa.com", CONTRASENA, Rol::Colaborador, false).await;
    for rol in ["supervisor", "gerencia", "colaborador"] {
        let (estado, json) = editar(&app, &cookie, id, json!({"rol": rol})).await;
        assert_eq!((estado, &json["rol"]), (StatusCode::OK, &json!(rol)));
    }
}

#[sqlx::test]
async fn rrhh_no_da_ni_quita_el_rol_rrhh_ni_admin(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let (_, cookie) = usuario_con_sesion(&pool, &app, "rrhh@empresa.com", Rol::Rrhh).await;
    let colab = crear_usuario(&pool, "colab@empresa.com", CONTRASENA, Rol::Colaborador, false).await;
    let otro = crear_usuario(&pool, "otro@empresa.com", CONTRASENA, Rol::Rrhh, false).await;
    for (id, nuevo, original) in [
        (colab, "rrhh", "colaborador"),
        (colab, "admin", "colaborador"),
        (otro, "colaborador", "rrhh"),
        (otro, "admin", "rrhh"),
    ] {
        // Con otro campo en el mismo cuerpo: tampoco debe guardarse a medias.
        let (estado, json) = editar(&app, &cookie, id, json!({"apellido": "Colado", "rol": nuevo})).await;
        assert_eq!(estado, StatusCode::FORBIDDEN, "{original} -> {nuevo}");
        assert_eq!(json["error"], "prohibido");
        assert_eq!(rol_de(&pool, id).await, original);
    }
    let (colados,): (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM usuarios WHERE apellido = 'Colado'").fetch_one(&pool).await.unwrap();
    assert_eq!(colados, 0);
    assert_eq!(contar_eventos(&pool, "usuario_editado").await, 0);
}

#[sqlx::test]
async fn rrhh_edita_los_datos_de_otra_persona_de_rrhh(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let (_, cookie) = usuario_con_sesion(&pool, &app, "rrhh@empresa.com", Rol::Rrhh).await;
    let otro = crear_usuario(&pool, "otro@empresa.com", CONTRASENA, Rol::Rrhh, false).await;
    let (estado, _) = editar(&app, &cookie, otro, json!({"apellido": "Uno"})).await;
    assert_eq!(estado, StatusCode::OK);
    // Mandar el mismo rol no es cambiarlo.
    let (estado, json) = editar(&app, &cookie, otro, json!({"apellido": "Dos", "rol": "rrhh"})).await;
    assert_eq!((estado, &json["apellido"]), (StatusCode::OK, &json!("Dos")));
}

#[sqlx::test]
async fn rrhh_no_se_gestiona_a_si_mismo(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let (id, cookie) = usuario_con_sesion(&pool, &app, "rrhh@empresa.com", Rol::Rrhh).await;
    for (metodo, ruta, cuerpo) in acciones_de_gestion(id) {
        let (estado, _, json) = pedir(&app, metodo, &ruta, Some(&cookie), cuerpo).await;
        assert_eq!((estado, &json["error"]), (StatusCode::CONFLICT, &json!("usuario_propio")), "{metodo} {ruta}");
    }
    let (estado, _) = editar(&app, &cookie, id, json!({"salario_mensual": "9999"})).await;
    assert_eq!(estado, StatusCode::CONFLICT);
    let (activo, salario): (bool, Option<rust_decimal::Decimal>) =
        sqlx::query_as("SELECT activo, salario_mensual FROM usuarios WHERE id = ?").bind(id).fetch_one(&pool).await.unwrap();
    assert!(activo);
    assert_ne!(salario, Some(rust_decimal::Decimal::from(9999)));
}

#[sqlx::test]
async fn rrhh_no_escribe_una_fecha_de_ingreso_futura(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let (_, cookie_admin) = admin_con_sesion(&pool, &app).await;
    let (_, cookie) = usuario_con_sesion(&pool, &app, "rrhh@empresa.com", Rol::Rrhh).await;
    let colab = crear_usuario(&pool, "colab@empresa.com", CONTRASENA, Rol::Colaborador, false).await;
    for fecha in ["2099-01-01", "1949-12-31"] {
        let (estado, json) = editar(&app, &cookie, colab, json!({"fecha_ingreso": fecha})).await;
        assert_eq!((estado, &json["error"]), (StatusCode::BAD_REQUEST, &json!("fecha_ingreso_invalida")), "{fecha}");
        let mut cuerpo = cuerpo_nuevo("nuevo@x.com", "900");
        cuerpo["fecha_ingreso"] = json!(fecha);
        let (estado, _, json) = pedir(&app, "POST", "/api/usuarios", Some(&cookie), Some(cuerpo)).await;
        assert_eq!((estado, &json["error"]), (StatusCode::BAD_REQUEST, &json!("fecha_ingreso_invalida")), "{fecha}");
    }
    // El admin conserva su comportamiento: no tiene ese límite.
    let (estado, _) = editar(&app, &cookie_admin, colab, json!({"fecha_ingreso": "2099-01-01"})).await;
    assert_eq!(estado, StatusCode::OK);
}

#[sqlx::test]
async fn ascender_y_cambiar_rol_a_la_vez(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let (_, cookie_admin) = admin_con_sesion(&pool, &app).await;
    let (_, cookie) = usuario_con_sesion(&pool, &app, "rrhh@empresa.com", Rol::Rrhh).await;
    for ronda in 0..20 {
        let id = crear_usuario(&pool, &format!("p{ronda}@empresa.com"), CONTRASENA, Rol::Colaborador, false).await;
        let (admin, rrhh) = tokio::join!(
            editar(&app, &cookie_admin, id, json!({"rol": "rrhh"})),
            editar(&app, &cookie, id, json!({"rol": "supervisor"})),
        );
        assert_eq!(admin.0, StatusCode::OK, "ronda {ronda}");
        assert!([StatusCode::OK, StatusCode::FORBIDDEN].contains(&rrhh.0), "ronda {ronda}: {}", rrhh.0);
        // Gane quien gane, RRHH nunca baja a alguien que ya es de RRHH.
        assert_eq!(rol_de(&pool, id).await, "rrhh", "ronda {ronda}");
    }
}
