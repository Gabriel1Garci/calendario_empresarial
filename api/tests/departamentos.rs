//! Pruebas de la API de departamentos (RRHH escribe; RRHH, Admin y Gerencia leen): supervisor, límites y horario.
//! Patrón: pruebas de integración contra MariaDB real (`#[sqlx::test]`) llamando al router sin red.

mod comun;

use axum::http::StatusCode;
use gestio_api::fechas::hoy_en_panama;
use gestio_api::roles::Rol;
use serde_json::{json, Value};
use sqlx::MySqlPool;

use comun::solicitudes::{departamento, pedir_vacaciones, persona_con_sesion};
use comun::{app_de_prueba, crear_usuario, login, pedir};

const CONTRASENA: &str = "clave-segura-123";

/// Crea un usuario de RRHH sin cambio de contraseña pendiente, inicia sesión y devuelve (id, cookie).
async fn rrhh_con_sesion(pool: &MySqlPool, app: &axum::Router) -> (u64, String) {
    let id = crear_usuario(pool, "rrhh.prueba@empresa.com", CONTRASENA, Rol::Rrhh, false).await;
    let (estado, cookie) = login(app, "rrhh.prueba@empresa.com", CONTRASENA).await;
    assert_eq!(estado, StatusCode::OK);
    (id, cookie.expect("cookie de RRHH"))
}

/// Crea un departamento por la API y devuelve su id.
async fn crear_departamento(app: &axum::Router, cookie: &str, nombre: &str) -> u64 {
    let (estado, _, json) = pedir(app, "POST", "/api/departamentos", Some(cookie), Some(json!({"nombre": nombre}))).await;
    assert_eq!(estado, StatusCode::CREATED);
    json["id"].as_u64().expect("id del departamento")
}

/// Pone a un usuario en un departamento.
async fn ubicar(pool: &MySqlPool, usuario_id: u64, departamento_id: u64) {
    sqlx::query("UPDATE usuarios SET departamento_id = ? WHERE id = ?")
        .bind(departamento_id)
        .bind(usuario_id)
        .execute(pool)
        .await
        .expect("ubicar usuario");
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
async fn rrhh_crea_departamento_con_valores_por_defecto(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let (rrhh_id, cookie) = rrhh_con_sesion(&pool, &app).await;
    let (estado, _, json) =
        pedir(&app, "POST", "/api/departamentos", Some(&cookie), Some(json!({"nombre": "  Ventas "}))).await;
    assert_eq!(estado, StatusCode::CREATED);
    assert_eq!(json["nombre"], "Ventas");
    assert_eq!(json["limite_por_dia"], 1);
    assert_eq!(json["limite_por_hora"], 1);
    assert_eq!(json["supervisor"], Value::Null);
    assert_eq!(json["cantidad_personas"], 0);
    assert_eq!(json["horario"]["dias_laborables"], json!(["lun", "mar", "mie", "jue", "vie"]));
    assert_eq!(json["horario"]["hora_entrada"], "08:00");
    assert_eq!(json["horario"]["hora_salida"], "17:00");
    assert_eq!(json["horario"]["tipo_jornada"], "diurna");
    assert_eq!(json["horario"]["horas_efectivas"], "8");
    let (_, nuevo, actor) = ultimo_evento(&pool, "departamento_creado").await;
    assert_eq!(nuevo.unwrap()["nombre"], "Ventas");
    assert_eq!(actor, Some(rrhh_id));
}

#[sqlx::test]
async fn nombre_repetido_sin_importar_mayusculas_da_409(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let (_, cookie) = rrhh_con_sesion(&pool, &app).await;
    crear_departamento(&app, &cookie, "Ventas").await;
    let (estado, _, json) =
        pedir(&app, "POST", "/api/departamentos", Some(&cookie), Some(json!({"nombre": "ventas"}))).await;
    assert_eq!(estado, StatusCode::CONFLICT);
    assert_eq!(json["error"], "departamento_duplicado");
    let (estado, _, json) =
        pedir(&app, "POST", "/api/departamentos", Some(&cookie), Some(json!({"nombre": "   "}))).await;
    assert_eq!(estado, StatusCode::BAD_REQUEST);
    assert_eq!(json["error"], "nombre_invalido");
}

#[sqlx::test]
async fn solo_rrhh_escribe_y_admin_lee(pool: MySqlPool) {
    crear_usuario(&pool, "colab@empresa.com", CONTRASENA, Rol::Colaborador, false).await;
    crear_usuario(&pool, "admin@empresa.com", CONTRASENA, Rol::Admin, false).await;
    let app = app_de_prueba(pool.clone()).await;
    let (_, cookie_colab) = login(&app, "colab@empresa.com", CONTRASENA).await;
    let (estado, _, json) = pedir(&app, "GET", "/api/departamentos", cookie_colab.as_deref(), None).await;
    assert_eq!(estado, StatusCode::FORBIDDEN);
    assert_eq!(json["error"], "prohibido");

    let (_, cookie_admin) = login(&app, "admin@empresa.com", CONTRASENA).await;
    let (estado, _, json) = pedir(&app, "GET", "/api/departamentos", cookie_admin.as_deref(), None).await;
    assert_eq!(estado, StatusCode::OK);
    assert_eq!(json[0]["nombre"], "Recursos Humanos");
    let (estado, _, _) =
        pedir(&app, "POST", "/api/departamentos", cookie_admin.as_deref(), Some(json!({"nombre": "Ventas"}))).await;
    assert_eq!(estado, StatusCode::FORBIDDEN);
}

#[sqlx::test]
async fn asignar_supervisor_valida_rol_y_departamento(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let (_, cookie) = rrhh_con_sesion(&pool, &app).await;
    let ventas = crear_departamento(&app, &cookie, "Ventas").await;
    let compras = crear_departamento(&app, &cookie, "Compras").await;
    let colaborador = crear_usuario(&pool, "colab@empresa.com", CONTRASENA, Rol::Colaborador, false).await;
    let ajeno = crear_usuario(&pool, "ajeno@empresa.com", CONTRASENA, Rol::Supervisor, false).await;
    let propio = crear_usuario(&pool, "propio@empresa.com", CONTRASENA, Rol::Supervisor, false).await;
    ubicar(&pool, colaborador, ventas).await;
    ubicar(&pool, ajeno, compras).await;
    ubicar(&pool, propio, ventas).await;
    let ruta = format!("/api/departamentos/{ventas}");
    let cuerpo = |supervisor: Value| json!({"nombre": "Ventas", "supervisor_id": supervisor});

    let (estado, _, json) = pedir(&app, "PUT", &ruta, Some(&cookie), Some(cuerpo(json!(colaborador)))).await;
    assert_eq!(estado, StatusCode::BAD_REQUEST);
    assert_eq!(json["error"], "no_es_supervisor");

    let (estado, _, json) = pedir(&app, "PUT", &ruta, Some(&cookie), Some(cuerpo(json!(ajeno)))).await;
    assert_eq!(estado, StatusCode::CONFLICT);
    assert_eq!(json["error"], "supervisor_de_otro_departamento");

    let (estado, _, json) = pedir(&app, "PUT", &ruta, Some(&cookie), Some(cuerpo(json!(99999)))).await;
    assert_eq!(estado, StatusCode::BAD_REQUEST);
    assert_eq!(json["error"], "supervisor_invalido");

    let (estado, _, json) = pedir(&app, "PUT", &ruta, Some(&cookie), Some(cuerpo(json!(propio)))).await;
    assert_eq!(estado, StatusCode::OK);
    assert_eq!(json["supervisor"]["nombre_completo"], "Ana Prueba");
    assert_eq!(json["supervisor"]["id"], propio);
    assert_eq!(json["cantidad_personas"], 2);
    let (antes, despues, _) = ultimo_evento(&pool, "departamento_editado").await;
    assert_eq!(antes.unwrap(), json!({"supervisor_id": null}));
    assert_eq!(despues.unwrap(), json!({"supervisor_id": propio}));

    let (estado, _, json) = pedir(&app, "PUT", &ruta, Some(&cookie), Some(cuerpo(Value::Null))).await;
    assert_eq!(estado, StatusCode::OK);
    assert_eq!(json["supervisor"], Value::Null);
}

#[sqlx::test]
async fn el_admin_no_cuenta_en_la_cantidad_de_personas(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let (_, cookie_rrhh) = rrhh_con_sesion(&pool, &app).await;
    let ventas = crear_departamento(&app, &cookie_rrhh, "Ventas").await;
    let colaborador = crear_usuario(&pool, "colab@empresa.com", CONTRASENA, Rol::Colaborador, false).await;
    let admin = crear_usuario(&pool, "admin@empresa.com", CONTRASENA, Rol::Admin, false).await;
    ubicar(&pool, colaborador, ventas).await;
    ubicar(&pool, admin, ventas).await;
    let (_, cookie_admin) = login(&app, "admin@empresa.com", CONTRASENA).await;

    for cookie in [cookie_rrhh.as_str(), cookie_admin.as_deref().expect("cookie del admin")] {
        let (estado, _, json) = pedir(&app, "GET", "/api/departamentos", Some(cookie), None).await;
        assert_eq!(estado, StatusCode::OK);
        let departamento = json.as_array().unwrap().iter().find(|d| d["id"] == ventas).expect("Ventas en la lista");
        assert_eq!(departamento["cantidad_personas"], 1);
    }
}

#[sqlx::test]
async fn candidatos_supervisor_solo_del_departamento(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let (_, cookie) = rrhh_con_sesion(&pool, &app).await;
    let ventas = crear_departamento(&app, &cookie, "Ventas").await;
    let compras = crear_departamento(&app, &cookie, "Compras").await;
    let bueno = crear_usuario(&pool, "bueno@empresa.com", CONTRASENA, Rol::Supervisor, false).await;
    let inactivo = crear_usuario(&pool, "inactivo@empresa.com", CONTRASENA, Rol::Supervisor, false).await;
    let ajeno = crear_usuario(&pool, "ajeno@empresa.com", CONTRASENA, Rol::Supervisor, false).await;
    let colaborador = crear_usuario(&pool, "colab@empresa.com", CONTRASENA, Rol::Colaborador, false).await;
    for id in [bueno, inactivo, colaborador] {
        ubicar(&pool, id, ventas).await;
    }
    ubicar(&pool, ajeno, compras).await;
    sqlx::query("UPDATE usuarios SET activo = FALSE WHERE id = ?").bind(inactivo).execute(&pool).await.unwrap();

    let (estado, _, json) =
        pedir(&app, "GET", &format!("/api/departamentos/{ventas}/candidatos-supervisor"), Some(&cookie), None).await;
    assert_eq!(estado, StatusCode::OK);
    let ids: Vec<u64> = json.as_array().unwrap().iter().map(|c| c["id"].as_u64().unwrap()).collect();
    assert_eq!(ids, vec![bueno]);
}

#[sqlx::test]
async fn limites_validos_e_invalidos(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let (_, cookie) = rrhh_con_sesion(&pool, &app).await;
    let id = crear_departamento(&app, &cookie, "Ventas").await;
    let ruta = format!("/api/departamentos/{id}/limites");

    let (estado, _, json) =
        pedir(&app, "PUT", &ruta, Some(&cookie), Some(json!({"limite_por_dia": 2, "limite_por_hora": 3}))).await;
    assert_eq!(estado, StatusCode::OK);
    assert_eq!(json["limite_por_dia"], 2);
    assert_eq!(json["limite_por_hora"], 3);
    let (antes, despues, _) = ultimo_evento(&pool, "limites_cambiados").await;
    assert_eq!(antes.unwrap(), json!({"limite_por_dia": 1, "limite_por_hora": 1}));
    assert_eq!(despues.unwrap(), json!({"limite_por_dia": 2, "limite_por_hora": 3}));

    let (estado, _, json) =
        pedir(&app, "PUT", &ruta, Some(&cookie), Some(json!({"limite_por_dia": 0, "limite_por_hora": 1}))).await;
    assert_eq!(estado, StatusCode::BAD_REQUEST);
    assert_eq!(json["error"], "limite_invalido");

    for cuerpo in [
        json!({"limite_por_dia": -1, "limite_por_hora": 1}),
        json!({"limite_por_dia": "dos", "limite_por_hora": 1}),
    ] {
        let (estado, _, json) = pedir(&app, "PUT", &ruta, Some(&cookie), Some(cuerpo)).await;
        assert_eq!(estado, StatusCode::BAD_REQUEST);
        assert_eq!(json["error"], "cuerpo_invalido");
    }
}

#[sqlx::test]
async fn horario_nocturno_valido_y_exceso_rechazado(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let (_, cookie) = rrhh_con_sesion(&pool, &app).await;
    let id = crear_departamento(&app, &cookie, "Ventas").await;
    let ruta = format!("/api/departamentos/{id}/horario");
    let cuerpo = |entrada: &str, salida: &str| {
        json!({"dias_laborables": ["lun", "mar", "mie", "jue", "vie"], "hora_entrada": entrada, "hora_salida": salida, "almuerzo_minutos": 60})
    };

    let (estado, _, json) = pedir(&app, "PUT", &ruta, Some(&cookie), Some(cuerpo("22:00", "06:00"))).await;
    assert_eq!(estado, StatusCode::OK);
    assert_eq!(json["horario"]["tipo_jornada"], "nocturna");
    assert_eq!(json["horario"]["vigente_desde"], hoy_en_panama().to_string());
    assert_eq!(json["horario"]["dias_laborables"], json!(["lun", "mar", "mie", "jue", "vie"]));

    let (estado, _, json) = pedir(&app, "PUT", &ruta, Some(&cookie), Some(cuerpo("21:00", "06:00"))).await;
    assert_eq!(estado, StatusCode::BAD_REQUEST);
    assert_eq!(json["error"], "horario_excede_maximo_legal");

    let (estado, _, json) = pedir(&app, "PUT", &ruta, Some(&cookie), Some(cuerpo("08:15", "17:00"))).await;
    assert_eq!(estado, StatusCode::BAD_REQUEST);
    assert_eq!(json["error"], "horario_fuera_de_bloques");

    let (estado, _, _) = pedir(&app, "PUT", &ruta, Some(&cookie), Some(cuerpo("07:00", "16:00"))).await;
    assert_eq!(estado, StatusCode::OK);
    let (filas,): (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM horarios_base WHERE departamento_id = ? AND vigente_desde = ?")
            .bind(id)
            .bind(hoy_en_panama())
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(filas, 1);
    let (_, nuevo, _) = ultimo_evento(&pool, "horario_cambiado").await;
    assert_eq!(nuevo.unwrap()["hora_entrada"], "07:00");
}

#[sqlx::test]
async fn horario_con_7_dias_da_400(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let (_, cookie) = rrhh_con_sesion(&pool, &app).await;
    let id = crear_departamento(&app, &cookie, "Ventas").await;
    let ruta = format!("/api/departamentos/{id}/horario");
    let cuerpo = json!({
        "dias_laborables": ["lun", "mar", "mie", "jue", "vie", "sab", "dom"],
        "hora_entrada": "08:00", "hora_salida": "17:00", "almuerzo_minutos": 60
    });
    let (estado, _, json) = pedir(&app, "PUT", &ruta, Some(&cookie), Some(cuerpo)).await;
    assert_eq!(estado, StatusCode::BAD_REQUEST);
    assert_eq!(json["error"], "dias_laborables_invalidos");
}

#[sqlx::test]
async fn departamento_inexistente_da_404(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let (_, cookie) = rrhh_con_sesion(&pool, &app).await;
    let (estado, _, json) = pedir(
        &app,
        "PUT",
        "/api/departamentos/9999/limites",
        Some(&cookie),
        Some(json!({"limite_por_dia": 1, "limite_por_hora": 1})),
    )
    .await;
    assert_eq!(estado, StatusCode::NOT_FOUND);
    assert_eq!(json["error"], "no_encontrado");
}

#[sqlx::test]
async fn no_se_puede_bajar_el_limite_por_debajo_de_lo_aprobado(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let (_, cookie) = rrhh_con_sesion(&pool, &app).await;
    let dep = departamento(&pool, "Ventas", None, 2, 1).await;
    // Dos personas de RRHH del departamento: sus solicitudes se autoaprueban y cuentan en él.
    for correo in ["rrhh.uno@empresa.com", "rrhh.dos@empresa.com"] {
        let (_, cookie_rrhh) = persona_con_sesion(&pool, &app, correo, Rol::Rrhh, Some(dep)).await;
        let (estado, json) = pedir_vacaciones(&app, &cookie_rrhh, "2027-03-03", "2027-03-03").await;
        assert_eq!((estado, json["estado"].as_str()), (StatusCode::CREATED, Some("aprobada")));
    }
    let ruta = format!("/api/departamentos/{dep}/limites");

    let (estado, _, json) =
        pedir(&app, "PUT", &ruta, Some(&cookie), Some(json!({"limite_por_dia": 1, "limite_por_hora": 1}))).await;
    assert_eq!((estado, json["error"].as_str()), (StatusCode::CONFLICT, Some("limite_menor_que_aprobado")));
    assert!(json["mensaje"].as_str().unwrap().contains("03/03/2027 (2 personas)"), "{json}");

    let (estado, _, _) =
        pedir(&app, "PUT", &ruta, Some(&cookie), Some(json!({"limite_por_dia": 2, "limite_por_hora": 1}))).await;
    assert_eq!(estado, StatusCode::OK);
}
