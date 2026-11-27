//! Pruebas de la gestión de usuarios (solo Admin): listar, crear, editar, activar, desactivar y desbloquear.
//! Patrón: pruebas de integración contra MariaDB real (`#[sqlx::test]`) llamando al router sin red.

mod comun;

use axum::http::StatusCode;
use gestio_api::roles::Rol;
use serde_json::{json, Value};
use sqlx::MySqlPool;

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
    assert_eq!(json.as_array().unwrap().len(), 2);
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
    let id_ana = lista.as_array().unwrap().iter().find(|u| u["correo"] == "ana@empresa.com").unwrap()["id"].clone();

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
