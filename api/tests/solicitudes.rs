//! Pruebas de la API de solicitudes: pedir, ver, reenviar y cancelar, con bloqueo de días y franjas llenos.
//! Patrón: pruebas de integración contra MariaDB real (`#[sqlx::test]`) llamando al router sin red.
//! Semana de prueba: lunes 2027-03-01 a domingo 2027-03-07 (sin feriados, siempre en el futuro).

mod comun;

use axum::http::StatusCode;
use gestio_api::roles::Rol;
use serde_json::{json, Value};
use sqlx::MySqlPool;

use comun::{app_de_prueba, crear_usuario, login, pedir};

const CONTRASENA: &str = "clave-segura-123";

/// Crea una persona con ese rol y departamento, inicia sesión y devuelve (id, cookie).
async fn persona_con_sesion(
    pool: &MySqlPool,
    app: &axum::Router,
    correo: &str,
    rol: Rol,
    departamento_id: Option<u64>,
) -> (u64, String) {
    let id = crear_usuario(pool, correo, CONTRASENA, rol, false).await;
    sqlx::query("UPDATE usuarios SET departamento_id = ? WHERE id = ?")
        .bind(departamento_id)
        .bind(id)
        .execute(pool)
        .await
        .expect("ubicar persona");
    let (estado, cookie) = login(app, correo, CONTRASENA).await;
    assert_eq!(estado, StatusCode::OK);
    (id, cookie.expect("cookie de la persona"))
}

/// Crea un departamento con horario lunes a viernes 08:00 a 17:00 vigente desde 2026-01-01.
async fn departamento(
    pool: &MySqlPool,
    nombre: &str,
    supervisor_id: Option<u64>,
    limite_por_dia: u32,
    limite_por_hora: u32,
) -> u64 {
    let id = sqlx::query(
        "INSERT INTO departamentos (nombre, supervisor_id, limite_por_dia, limite_por_hora, creado_en, actualizado_en) \
         VALUES (?, ?, ?, ?, UTC_TIMESTAMP(3), UTC_TIMESTAMP(3))",
    )
    .bind(nombre)
    .bind(supervisor_id)
    .bind(limite_por_dia)
    .bind(limite_por_hora)
    .execute(pool)
    .await
    .expect("insertar departamento")
    .last_insert_id();
    sqlx::query(
        "INSERT INTO horarios_base (departamento_id, vigente_desde, dias_laborables, hora_entrada, hora_salida, \
         almuerzo_minutos, creado_en) VALUES (?, '2026-01-01', 'lun,mar,mie,jue,vie', '08:00', '17:00', 60, UTC_TIMESTAMP(3))",
    )
    .bind(id)
    .execute(pool)
    .await
    .expect("insertar horario");
    id
}

/// Id de un tipo de permiso del catálogo precargado.
async fn tipo_permiso(pool: &MySqlPool, nombre: &str) -> u64 {
    let (id,): (u64,) = sqlx::query_as("SELECT id FROM tipos_permiso WHERE nombre = ?")
        .bind(nombre)
        .fetch_one(pool)
        .await
        .expect("tipo de permiso");
    id
}

/// Pide unas vacaciones por la API.
async fn pedir_vacaciones(app: &axum::Router, cookie: &str, inicio: &str, fin: &str) -> (StatusCode, Value) {
    let cuerpo = json!({"tipo": "vacaciones", "fecha_inicio": inicio, "fecha_fin": fin});
    let (estado, _, json) = pedir(app, "POST", "/api/solicitudes", Some(cookie), Some(cuerpo)).await;
    (estado, json)
}

/// Pide un permiso de día (un solo día) por la API.
async fn pedir_permiso_de_dia(app: &axum::Router, cookie: &str, tipo_permiso_id: u64, dia: &str) -> (StatusCode, Value) {
    let cuerpo = json!({"tipo": "permiso_dia", "tipo_permiso_id": tipo_permiso_id, "fecha_inicio": dia});
    let (estado, _, json) = pedir(app, "POST", "/api/solicitudes", Some(cookie), Some(cuerpo)).await;
    (estado, json)
}

/// Pide un permiso por horas por la API.
async fn pedir_permiso_por_horas(
    app: &axum::Router,
    cookie: &str,
    tipo_permiso_id: u64,
    dia: &str,
    desde: &str,
    hasta: &str,
) -> (StatusCode, Value) {
    let cuerpo = json!({
        "tipo": "permiso_horas", "tipo_permiso_id": tipo_permiso_id,
        "fecha_inicio": dia, "hora_inicio": desde, "hora_fin": hasta
    });
    let (estado, _, json) = pedir(app, "POST", "/api/solicitudes", Some(cookie), Some(cuerpo)).await;
    (estado, json)
}

/// Lee de la auditoría el último evento de esa acción: (valor_nuevo, usuario_id).
async fn ultimo_evento(pool: &MySqlPool, accion: &str) -> (Option<Value>, Option<u64>) {
    let (nuevo, actor): (Option<String>, Option<u64>) = sqlx::query_as(
        "SELECT CAST(valor_nuevo AS CHAR), usuario_id FROM auditoria WHERE accion = ? ORDER BY id DESC LIMIT 1",
    )
    .bind(accion)
    .fetch_one(pool)
    .await
    .expect("evento de auditoría");
    (nuevo.map(|texto| serde_json::from_str(&texto).unwrap()), actor)
}

/// Cuenta las unidades de cupo guardadas de una solicitud.
async fn contar_unidades(pool: &MySqlPool, solicitud_id: u64) -> i64 {
    let (total,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM cupos_solicitud WHERE solicitud_id = ?")
        .bind(solicitud_id)
        .fetch_one(pool)
        .await
        .expect("contar unidades");
    total
}

#[sqlx::test]
async fn colaborador_pide_vacaciones_y_queda_pendiente_del_supervisor(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let (supervisor_id, _) = persona_con_sesion(&pool, &app, "sup@empresa.com", Rol::Supervisor, None).await;
    let dep = departamento(&pool, "Ventas", Some(supervisor_id), 2, 2).await;
    let (colaborador_id, cookie) = persona_con_sesion(&pool, &app, "col@empresa.com", Rol::Colaborador, Some(dep)).await;
    let (estado, json) = pedir_vacaciones(&app, &cookie, "2027-03-01", "2027-03-05").await;
    assert_eq!(estado, StatusCode::CREATED);
    assert_eq!(json["estado"], "pendiente_supervisor");
    assert_eq!(json["tipo"], "vacaciones");
    assert_eq!(json["dias_de_cupo"], 5);
    assert_eq!(json["con_goce"], Value::Null);
    assert_eq!(json["horas"], Value::Null);
    assert_eq!(json["solicitante"]["id"], colaborador_id);
    assert_eq!(json["departamento"]["nombre"], "Ventas");
    assert_eq!(contar_unidades(&pool, json["id"].as_u64().unwrap()).await, 5);
    let (nuevo, actor) = ultimo_evento(&pool, "solicitud_creada").await;
    assert_eq!(nuevo.unwrap()["estado"], "pendiente_supervisor");
    assert_eq!(actor, Some(colaborador_id));
}

#[sqlx::test]
async fn sin_supervisor_o_siendo_supervisor_va_directo_a_rrhh(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let sin_supervisor = departamento(&pool, "Sin jefe", None, 2, 2).await;
    let (_, cookie_a) = persona_con_sesion(&pool, &app, "a@empresa.com", Rol::Colaborador, Some(sin_supervisor)).await;
    let (estado, json) = pedir_vacaciones(&app, &cookie_a, "2027-03-01", "2027-03-02").await;
    assert_eq!(estado, StatusCode::CREATED);
    assert_eq!(json["estado"], "pendiente_rrhh");

    let (supervisor_id, cookie_s) = persona_con_sesion(&pool, &app, "s@empresa.com", Rol::Supervisor, None).await;
    let con_supervisor = departamento(&pool, "Con jefe", Some(supervisor_id), 2, 2).await;
    sqlx::query("UPDATE usuarios SET departamento_id = ? WHERE id = ?")
        .bind(con_supervisor)
        .bind(supervisor_id)
        .execute(&pool)
        .await
        .unwrap();
    let (estado, json) = pedir_vacaciones(&app, &cookie_s, "2027-03-01", "2027-03-02").await;
    assert_eq!(estado, StatusCode::CREATED);
    assert_eq!(json["estado"], "pendiente_rrhh");
}

#[sqlx::test]
async fn rrhh_se_autoaprueba(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let dep = departamento(&pool, "Personas", None, 2, 2).await;
    let (rrhh_id, cookie) = persona_con_sesion(&pool, &app, "rrhh@empresa.com", Rol::Rrhh, Some(dep)).await;
    let (estado, json) = pedir_vacaciones(&app, &cookie, "2027-03-01", "2027-03-05").await;
    assert_eq!(estado, StatusCode::CREATED);
    assert_eq!(json["estado"], "aprobada");
    let (nuevo, actor) = ultimo_evento(&pool, "solicitud_aprobada").await;
    assert_eq!(nuevo.unwrap()["autoaprobada"], true);
    assert_eq!(actor, Some(rrhh_id));
}

#[sqlx::test]
async fn permiso_de_dia_toma_el_goce_del_tipo(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let dep = departamento(&pool, "Ventas", None, 2, 2).await;
    let (_, cookie) = persona_con_sesion(&pool, &app, "col@empresa.com", Rol::Colaborador, Some(dep)).await;
    let tramite = tipo_permiso(&pool, "Trámite personal").await;
    let (estado, json) = pedir_permiso_de_dia(&app, &cookie, tramite, "2027-03-02").await;
    assert_eq!(estado, StatusCode::CREATED);
    assert_eq!(json["con_goce"], false);
    assert_eq!(json["tipo_permiso"]["nombre"], "Trámite personal");
    assert_eq!(json["dias_de_cupo"], 1);
    let cita = tipo_permiso(&pool, "Cita médica").await;
    let (_, json) = pedir_permiso_de_dia(&app, &cookie, cita, "2027-03-03").await;
    assert_eq!(json["con_goce"], true);
}

#[sqlx::test]
async fn permiso_sin_tipo_valido_se_rechaza(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let dep = departamento(&pool, "Ventas", None, 2, 2).await;
    let (_, cookie) = persona_con_sesion(&pool, &app, "col@empresa.com", Rol::Colaborador, Some(dep)).await;
    let cuerpo = json!({"tipo": "permiso_dia", "fecha_inicio": "2027-03-02"});
    let (estado, _, json) = pedir(&app, "POST", "/api/solicitudes", Some(&cookie), Some(cuerpo)).await;
    assert_eq!((estado, json["error"].as_str()), (StatusCode::BAD_REQUEST, Some("tipo_permiso_invalido")));
    let (estado, json) = pedir_permiso_de_dia(&app, &cookie, 999_999, "2027-03-02").await;
    assert_eq!((estado, json["error"].as_str()), (StatusCode::BAD_REQUEST, Some("tipo_permiso_invalido")));
}

#[sqlx::test]
async fn permiso_de_dia_en_fin_de_semana_se_rechaza_y_vacaciones_no(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let dep = departamento(&pool, "Ventas", None, 2, 2).await;
    let (_, cookie) = persona_con_sesion(&pool, &app, "col@empresa.com", Rol::Colaborador, Some(dep)).await;
    let cita = tipo_permiso(&pool, "Cita médica").await;
    let cuerpo = json!({"tipo": "permiso_dia", "tipo_permiso_id": cita, "fecha_inicio": "2027-03-06", "fecha_fin": "2027-03-07"});
    let (estado, _, json) = pedir(&app, "POST", "/api/solicitudes", Some(&cookie), Some(cuerpo)).await;
    assert_eq!((estado, json["error"].as_str()), (StatusCode::BAD_REQUEST, Some("sin_dias_laborables")));
    assert_eq!(json["mensaje"], "El rango elegido no tiene días laborables.");
    let (estado, json) = pedir_vacaciones(&app, &cookie, "2027-03-06", "2027-03-07").await;
    assert_eq!(estado, StatusCode::CREATED);
    assert_eq!(json["dias_de_cupo"], 0);
}

#[sqlx::test]
async fn permiso_por_horas_valida_horario_y_bloques(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let dep = departamento(&pool, "Ventas", None, 2, 2).await;
    let (_, cookie) = persona_con_sesion(&pool, &app, "col@empresa.com", Rol::Colaborador, Some(dep)).await;
    let cita = tipo_permiso(&pool, "Cita médica").await;
    let (estado, json) = pedir_permiso_por_horas(&app, &cookie, cita, "2027-03-02", "09:00", "10:30").await;
    assert_eq!(estado, StatusCode::CREATED);
    assert_eq!(json["horas"], "1.5");
    assert_eq!(json["hora_inicio"], "09:00");
    assert_eq!(json["hora_fin"], "10:30");
    assert_eq!(json["dias_de_cupo"], 0);
    let id = json["id"].as_u64().unwrap();
    assert_eq!(contar_unidades(&pool, id).await, 3);
    let (franjas,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM cupos_solicitud WHERE solicitud_id = ? AND franja_inicio IS NOT NULL")
        .bind(id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(franjas, 3);

    let (estado, json) = pedir_permiso_por_horas(&app, &cookie, cita, "2027-03-03", "07:30", "09:00").await;
    assert_eq!((estado, json["error"].as_str()), (StatusCode::BAD_REQUEST, Some("fuera_de_horario")));
    let (estado, json) = pedir_permiso_por_horas(&app, &cookie, cita, "2027-03-06", "09:00", "10:00").await;
    assert_eq!((estado, json["error"].as_str()), (StatusCode::BAD_REQUEST, Some("dia_no_laborable")));
    let cuerpo = json!({"tipo": "permiso_horas", "tipo_permiso_id": cita, "fecha_inicio": "2027-03-03"});
    let (estado, _, json) = pedir(&app, "POST", "/api/solicitudes", Some(&cookie), Some(cuerpo)).await;
    assert_eq!((estado, json["error"].as_str()), (StatusCode::BAD_REQUEST, Some("horas_obligatorias")));
}

#[sqlx::test]
async fn fechas_pasadas_y_rangos_invalidos(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let dep = departamento(&pool, "Ventas", None, 2, 2).await;
    let (_, cookie) = persona_con_sesion(&pool, &app, "col@empresa.com", Rol::Colaborador, Some(dep)).await;
    let (estado, json) = pedir_vacaciones(&app, &cookie, "2026-01-05", "2026-01-06").await;
    assert_eq!((estado, json["error"].as_str()), (StatusCode::BAD_REQUEST, Some("fecha_pasada")));
    let (estado, json) = pedir_vacaciones(&app, &cookie, "2027-03-05", "2027-03-01").await;
    assert_eq!((estado, json["error"].as_str()), (StatusCode::BAD_REQUEST, Some("rango_invalido")));
    let (estado, json) = pedir_vacaciones(&app, &cookie, "2027-03-01", "2028-03-05").await;
    assert_eq!((estado, json["error"].as_str()), (StatusCode::BAD_REQUEST, Some("rango_invalido")));
    let cuerpo = json!({"tipo": "licencia", "fecha_inicio": "2027-03-01"});
    let (estado, _, json) = pedir(&app, "POST", "/api/solicitudes", Some(&cookie), Some(cuerpo)).await;
    assert_eq!((estado, json["error"].as_str()), (StatusCode::BAD_REQUEST, Some("tipo_invalido")));
}

#[sqlx::test]
async fn misma_persona_no_puede_superponer(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let dep = departamento(&pool, "Ventas", None, 3, 3).await;
    let (_, cookie) = persona_con_sesion(&pool, &app, "col@empresa.com", Rol::Colaborador, Some(dep)).await;
    let cita = tipo_permiso(&pool, "Cita médica").await;
    let (estado, _) = pedir_vacaciones(&app, &cookie, "2027-03-01", "2027-03-05").await;
    assert_eq!(estado, StatusCode::CREATED);
    let (estado, json) = pedir_permiso_de_dia(&app, &cookie, cita, "2027-03-03").await;
    assert_eq!((estado, json["error"].as_str()), (StatusCode::CONFLICT, Some("solicitud_superpuesta")));
    assert_eq!(json["mensaje"], "Ya tienes otra solicitud en esas fechas.");

    let (estado, _) = pedir_permiso_por_horas(&app, &cookie, cita, "2027-03-09", "09:00", "10:00").await;
    assert_eq!(estado, StatusCode::CREATED);
    let (estado, _) = pedir_permiso_por_horas(&app, &cookie, cita, "2027-03-09", "14:00", "15:00").await;
    assert_eq!(estado, StatusCode::CREATED);
    let (estado, json) = pedir_permiso_por_horas(&app, &cookie, cita, "2027-03-09", "09:30", "11:00").await;
    assert_eq!((estado, json["error"].as_str()), (StatusCode::CONFLICT, Some("solicitud_superpuesta")));
}

#[sqlx::test]
async fn dia_lleno_se_rechaza_al_pedir(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let dep = departamento(&pool, "Ventas", None, 1, 1).await;
    let (_, cookie_rrhh) = persona_con_sesion(&pool, &app, "rrhh@empresa.com", Rol::Rrhh, Some(dep)).await;
    let (_, cookie) = persona_con_sesion(&pool, &app, "col@empresa.com", Rol::Colaborador, Some(dep)).await;
    let tramite = tipo_permiso(&pool, "Trámite personal").await;
    let (estado, json) = pedir_permiso_de_dia(&app, &cookie_rrhh, tramite, "2027-03-03").await;
    assert_eq!((estado, json["estado"].as_str()), (StatusCode::CREATED, Some("aprobada")));

    let (estado, json) = pedir_vacaciones(&app, &cookie, "2027-03-01", "2027-03-05").await;
    assert_eq!((estado, json["error"].as_str()), (StatusCode::CONFLICT, Some("dia_no_disponible")));
    assert!(json["mensaje"].as_str().unwrap().contains("03/03/2027"));

    // Los contadores de día y de hora son independientes (regla 10).
    let (estado, _) = pedir_permiso_por_horas(&app, &cookie, tramite, "2027-03-03", "09:00", "10:00").await;
    assert_eq!(estado, StatusCode::CREATED);
}

#[sqlx::test]
async fn disponibilidad_marca_llenos_feriados_y_no_laborables(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let dep = departamento(&pool, "Ventas", None, 1, 1).await;
    let (_, cookie_rrhh) = persona_con_sesion(&pool, &app, "rrhh@empresa.com", Rol::Rrhh, Some(dep)).await;
    let (_, cookie) = persona_con_sesion(&pool, &app, "col@empresa.com", Rol::Colaborador, Some(dep)).await;
    let tramite = tipo_permiso(&pool, "Trámite personal").await;
    pedir_permiso_de_dia(&app, &cookie_rrhh, tramite, "2027-03-03").await;
    pedir_permiso_por_horas(&app, &cookie_rrhh, tramite, "2027-03-02", "09:00", "10:00").await;
    sqlx::query(
        "INSERT INTO feriados (fecha, nombre, activo, precargado, creado_en, actualizado_en) \
         VALUES ('2027-03-04', 'Feriado de prueba', TRUE, FALSE, UTC_TIMESTAMP(3), UTC_TIMESTAMP(3)) \
         ON DUPLICATE KEY UPDATE activo = TRUE",
    )
    .execute(&pool)
    .await
    .unwrap();

    let (estado, _, json) =
        pedir(&app, "GET", "/api/solicitudes/disponibilidad?desde=2027-03-01&hasta=2027-03-07", Some(&cookie), None).await;
    assert_eq!(estado, StatusCode::OK);
    assert_eq!(json["departamento_id"], dep);
    assert_eq!(json["limite_por_dia"], 1);
    let dias = json["dias"].as_array().unwrap();
    assert_eq!(dias.len(), 7);
    assert_eq!(dias[2]["fecha"], "2027-03-03");
    assert_eq!(dias[2]["lleno"], true);
    assert_eq!(dias[3]["feriado"], true);
    assert_eq!(dias[5]["laborable"], false);
    assert_eq!(dias[0]["hora_entrada"], "08:00");
    assert_eq!(dias[0]["hora_salida"], "17:00");
    assert_eq!(dias[0]["lleno"], false);
    assert_eq!(json["franjas_llenas"], json!([{"fecha": "2027-03-02", "inicio": "09:00"}, {"fecha": "2027-03-02", "inicio": "09:30"}]));

    let (estado, _, json) =
        pedir(&app, "GET", "/api/solicitudes/disponibilidad?desde=2027-03-07&hasta=2027-03-01", Some(&cookie), None).await;
    assert_eq!((estado, json["error"].as_str()), (StatusCode::BAD_REQUEST, Some("rango_invalido")));
    let (estado, _, json) =
        pedir(&app, "GET", "/api/solicitudes/disponibilidad?desde=2027-01-01&hasta=2028-03-01", Some(&cookie), None).await;
    assert_eq!((estado, json["error"].as_str()), (StatusCode::BAD_REQUEST, Some("rango_invalido")));
}

#[sqlx::test]
async fn cancelar_pendiente_y_aprobada(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let dep = departamento(&pool, "Ventas", None, 1, 1).await;
    let (_, cookie_rrhh) = persona_con_sesion(&pool, &app, "rrhh@empresa.com", Rol::Rrhh, Some(dep)).await;
    let (_, cookie) = persona_con_sesion(&pool, &app, "col@empresa.com", Rol::Colaborador, Some(dep)).await;
    let (_, cookie_otra) = persona_con_sesion(&pool, &app, "otra@empresa.com", Rol::Colaborador, Some(dep)).await;
    let tramite = tipo_permiso(&pool, "Trámite personal").await;

    let (_, pendiente) = pedir_vacaciones(&app, &cookie, "2027-03-08", "2027-03-09").await;
    let ruta = format!("/api/solicitudes/{}/cancelar", pendiente["id"]);
    let (estado, _, json) = pedir(&app, "POST", &ruta, Some(&cookie_otra), None).await;
    assert_eq!((estado, json["error"].as_str()), (StatusCode::NOT_FOUND, Some("no_encontrado")));
    let (estado, _, json) = pedir(&app, "POST", &ruta, Some(&cookie), None).await;
    assert_eq!((estado, json["estado"].as_str()), (StatusCode::OK, Some("cancelada")));
    let (estado, _, json) = pedir(&app, "POST", &ruta, Some(&cookie), None).await;
    assert_eq!((estado, json["error"].as_str()), (StatusCode::CONFLICT, Some("transicion_invalida")));

    let (_, aprobada) = pedir_permiso_de_dia(&app, &cookie_rrhh, tramite, "2027-03-03").await;
    let (estado, _) = pedir_vacaciones(&app, &cookie, "2027-03-01", "2027-03-05").await;
    assert_eq!(estado, StatusCode::CONFLICT);
    let ruta = format!("/api/solicitudes/{}/cancelar", aprobada["id"]);
    let (estado, _, json) = pedir(&app, "POST", &ruta, Some(&cookie_rrhh), None).await;
    assert_eq!((estado, json["estado"].as_str()), (StatusCode::OK, Some("cancelada")));
    let (estado, _) = pedir_vacaciones(&app, &cookie, "2027-03-01", "2027-03-05").await;
    assert_eq!(estado, StatusCode::CREATED);
}

#[sqlx::test]
async fn rrhh_solo_cancela_aprobadas_y_solo_antes_del_inicio(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let dep = departamento(&pool, "Ventas", None, 2, 2).await;
    let (_, cookie_rrhh) = persona_con_sesion(&pool, &app, "rrhh@empresa.com", Rol::Rrhh, Some(dep)).await;
    let (_, cookie) = persona_con_sesion(&pool, &app, "col@empresa.com", Rol::Colaborador, Some(dep)).await;
    let (_, pendiente) = pedir_vacaciones(&app, &cookie, "2027-03-01", "2027-03-02").await;
    let ruta = format!("/api/solicitudes/{}/cancelar", pendiente["id"]);
    let (estado, _, _) = pedir(&app, "POST", &ruta, Some(&cookie_rrhh), None).await;
    assert_eq!(estado, StatusCode::NOT_FOUND);

    let (_, propia) = pedir_vacaciones(&app, &cookie_rrhh, "2027-03-08", "2027-03-09").await;
    sqlx::query("UPDATE solicitudes SET fecha_inicio = CURDATE() - INTERVAL 1 DAY WHERE id = ?")
        .bind(propia["id"].as_u64().unwrap())
        .execute(&pool)
        .await
        .unwrap();
    let ruta = format!("/api/solicitudes/{}/cancelar", propia["id"]);
    let (estado, _, json) = pedir(&app, "POST", &ruta, Some(&cookie_rrhh), None).await;
    assert_eq!((estado, json["error"].as_str()), (StatusCode::CONFLICT, Some("cancelacion_fuera_de_plazo")));
}

#[sqlx::test]
async fn reenviar_solo_devueltas(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let (supervisor_id, _) = persona_con_sesion(&pool, &app, "sup@empresa.com", Rol::Supervisor, None).await;
    let dep = departamento(&pool, "Ventas", Some(supervisor_id), 2, 2).await;
    let (_, cookie) = persona_con_sesion(&pool, &app, "col@empresa.com", Rol::Colaborador, Some(dep)).await;
    let (_, creada) = pedir_vacaciones(&app, &cookie, "2027-03-01", "2027-03-05").await;
    let id = creada["id"].as_u64().unwrap();
    let ruta = format!("/api/solicitudes/{id}");
    let nueva = json!({"tipo": "vacaciones", "fecha_inicio": "2027-03-08", "fecha_fin": "2027-03-10"});

    let (estado, _, json) = pedir(&app, "PUT", &ruta, Some(&cookie), Some(nueva.clone())).await;
    assert_eq!((estado, json["error"].as_str()), (StatusCode::CONFLICT, Some("transicion_invalida")));

    sqlx::query("UPDATE solicitudes SET estado = 'devuelta', mensaje_devolucion = 'Ajusta las fechas.' WHERE id = ?")
        .bind(id)
        .execute(&pool)
        .await
        .unwrap();
    let (estado, _, json) = pedir(&app, "PUT", &ruta, Some(&cookie), Some(nueva)).await;
    assert_eq!(estado, StatusCode::OK);
    assert_eq!(json["estado"], "pendiente_supervisor");
    assert_eq!(json["mensaje_devolucion"], Value::Null);
    assert_eq!(json["fecha_inicio"], "2027-03-08");
    assert_eq!(json["dias_de_cupo"], 3);
    assert_eq!(contar_unidades(&pool, id).await, 3);
    let (nuevo, _) = ultimo_evento(&pool, "solicitud_reenviada").await;
    assert_eq!(nuevo.unwrap()["estado"], "pendiente_supervisor");
}

#[sqlx::test]
async fn mias_lista_las_propias_mas_recientes_primero(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let dep = departamento(&pool, "Ventas", None, 3, 3).await;
    let (_, cookie) = persona_con_sesion(&pool, &app, "col@empresa.com", Rol::Colaborador, Some(dep)).await;
    let (_, otra) = persona_con_sesion(&pool, &app, "otra@empresa.com", Rol::Colaborador, Some(dep)).await;
    let (_, primera) = pedir_vacaciones(&app, &cookie, "2027-03-01", "2027-03-02").await;
    let (_, segunda) = pedir_vacaciones(&app, &cookie, "2027-03-08", "2027-03-09").await;
    pedir_vacaciones(&app, &otra, "2027-03-15", "2027-03-16").await;
    let (estado, _, json) = pedir(&app, "GET", "/api/solicitudes/mias", Some(&cookie), None).await;
    assert_eq!(estado, StatusCode::OK);
    let ids: Vec<&Value> = json.as_array().unwrap().iter().map(|s| &s["id"]).collect();
    assert_eq!(ids, vec![&segunda["id"], &primera["id"]]);
}

#[sqlx::test]
async fn gerencia_y_admin_no_piden(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let dep = departamento(&pool, "Ventas", None, 2, 2).await;
    for (correo, rol) in [("ger@empresa.com", Rol::Gerencia), ("adm@empresa.com", Rol::Admin)] {
        let (_, cookie) = persona_con_sesion(&pool, &app, correo, rol, Some(dep)).await;
        let (estado, _) = pedir_vacaciones(&app, &cookie, "2027-03-01", "2027-03-02").await;
        assert_eq!(estado, StatusCode::FORBIDDEN);
    }
}

#[sqlx::test]
async fn sin_departamento_da_409(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let (_, cookie) = persona_con_sesion(&pool, &app, "col@empresa.com", Rol::Colaborador, None).await;
    let (estado, json) = pedir_vacaciones(&app, &cookie, "2027-03-01", "2027-03-02").await;
    assert_eq!((estado, json["error"].as_str()), (StatusCode::CONFLICT, Some("sin_departamento")));
    assert_eq!(json["mensaje"], "Primero RRHH debe asignarte a un departamento.");
}
