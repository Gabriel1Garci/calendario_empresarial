//! Pruebas de aprobaciones en dos niveles, rechazo, devolución automática de las que compiten y carrera por el
//! último cupo. Patrón: pruebas de integración contra MariaDB real (`#[sqlx::test]`) llamando al router sin red.
//! Semana de prueba: lunes 2027-03-01 a domingo 2027-03-07 (sin feriados, siempre en el futuro).

mod comun;

use axum::http::StatusCode;
use gestio_api::roles::Rol;
use serde_json::{json, Value};
use sqlx::MySqlPool;

use comun::solicitudes::{
    departamento, pedir_permiso_de_dia, pedir_permiso_por_horas, pedir_permiso_por_horas_entre, pedir_vacaciones, persona_con_sesion, tipo_permiso,
    ultimo_evento,
};
use comun::{app_de_prueba, pedir};

/// Llama a un POST de decisión sobre una solicitud con el cuerpo dado.
async fn decidir(app: &axum::Router, cookie: &str, id: u64, accion: &str, cuerpo: Value) -> (StatusCode, Value) {
    let ruta = format!("/api/solicitudes/{id}/{accion}");
    let (estado, _, json) = pedir(app, "POST", &ruta, Some(cookie), Some(cuerpo)).await;
    (estado, json)
}

/// Id de una solicitud devuelta por la API.
fn id_de(solicitud: &Value) -> u64 {
    solicitud["id"].as_u64().expect("id de solicitud")
}

/// Estado guardado en la base de una solicitud.
async fn estado_en_base(pool: &MySqlPool, id: u64) -> String {
    let (estado,): (String,) = sqlx::query_as("SELECT estado FROM solicitudes WHERE id = ?")
        .bind(id)
        .fetch_one(pool)
        .await
        .expect("estado de la solicitud");
    estado
}

/// Mensaje de devolución guardado de una solicitud.
async fn mensaje_de_devolucion(pool: &MySqlPool, id: u64) -> Option<String> {
    let (mensaje,): (Option<String>,) = sqlx::query_as("SELECT mensaje_devolucion FROM solicitudes WHERE id = ?")
        .bind(id)
        .fetch_one(pool)
        .await
        .expect("mensaje de la solicitud");
    mensaje
}

#[sqlx::test]
async fn flujo_completo_supervisor_y_rrhh_con_goce(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let (supervisor_id, cookie_supervisor) = persona_con_sesion(&pool, &app, "sup@empresa.com", Rol::Supervisor, None).await;
    let dep = departamento(&pool, "Ventas", Some(supervisor_id), 2, 2).await;
    let (_, cookie_rrhh) = persona_con_sesion(&pool, &app, "rrhh@empresa.com", Rol::Rrhh, None).await;
    let (_, cookie) = persona_con_sesion(&pool, &app, "col@empresa.com", Rol::Colaborador, Some(dep)).await;
    let cita = tipo_permiso(&pool, "Cita médica").await;
    let (_, creada) = pedir_permiso_de_dia(&app, &cookie, cita, "2027-03-02").await;
    let id = id_de(&creada);

    let (estado, _, bandeja) = pedir(&app, "GET", "/api/solicitudes/bandeja-supervisor", Some(&cookie_supervisor), None).await;
    assert_eq!(estado, StatusCode::OK);
    assert_eq!(bandeja.as_array().unwrap().iter().map(id_de).collect::<Vec<_>>(), vec![id]);

    let (estado, json) = decidir(&app, &cookie_supervisor, id, "aprobar-supervisor", json!({"con_goce": false})).await;
    assert_eq!((estado, json["estado"].as_str(), json["con_goce"].as_bool()), (StatusCode::OK, Some("pendiente_rrhh"), Some(false)));
    let (_, actor) = ultimo_evento(&pool, "solicitud_aprobada_supervisor").await;
    assert_eq!(actor, Some(supervisor_id));

    let (estado, json) = decidir(&app, &cookie_rrhh, id, "aprobar-rrhh", json!({"con_goce": true})).await;
    assert_eq!((estado, json["estado"].as_str(), json["con_goce"].as_bool()), (StatusCode::OK, Some("aprobada"), Some(true)));
    let (nuevo, _) = ultimo_evento(&pool, "solicitud_aprobada").await;
    let nuevo = nuevo.unwrap();
    assert_eq!((&nuevo["autoaprobada"], &nuevo["con_goce"]), (&json!(false), &json!(true)));
    // RRHH cambió el goce de `false` (lo dejó el supervisor) a `true`: la auditoría guarda el anterior y el nuevo.
    let (anterior,): (Option<String>,) = sqlx::query_as(
        "SELECT CAST(valor_anterior AS CHAR) FROM auditoria WHERE accion = 'solicitud_aprobada' ORDER BY id DESC LIMIT 1",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    let anterior: Value = serde_json::from_str(&anterior.unwrap()).unwrap();
    assert_eq!(anterior["con_goce"], false);
}

#[sqlx::test]
async fn supervisor_de_otro_departamento_no_ve_ni_aprueba(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let (supervisor_id, _) = persona_con_sesion(&pool, &app, "sup@empresa.com", Rol::Supervisor, None).await;
    let dep = departamento(&pool, "Ventas", Some(supervisor_id), 2, 2).await;
    let (otro_id, cookie_otro) = persona_con_sesion(&pool, &app, "otro@empresa.com", Rol::Supervisor, None).await;
    departamento(&pool, "Soporte", Some(otro_id), 2, 2).await;
    let (_, cookie) = persona_con_sesion(&pool, &app, "col@empresa.com", Rol::Colaborador, Some(dep)).await;
    let (_, creada) = pedir_vacaciones(&app, &cookie, "2027-03-01", "2027-03-02").await;
    let id = id_de(&creada);

    let (estado, _, bandeja) = pedir(&app, "GET", "/api/solicitudes/bandeja-supervisor", Some(&cookie_otro), None).await;
    assert_eq!((estado, bandeja), (StatusCode::OK, json!([])));
    let (estado, json) = decidir(&app, &cookie_otro, id, "aprobar-supervisor", json!({})).await;
    assert_eq!((estado, json["error"].as_str()), (StatusCode::NOT_FOUND, Some("no_encontrado")));
    let (estado, _) = decidir(&app, &cookie_otro, id, "rechazar", json!({"motivo": "No"})).await;
    assert_eq!(estado, StatusCode::NOT_FOUND);
    let (estado, _) = decidir(&app, &cookie, id, "aprobar-rrhh", json!({})).await;
    assert_eq!(estado, StatusCode::FORBIDDEN);
    assert_eq!(estado_en_base(&pool, id).await, "pendiente_supervisor");
}

#[sqlx::test]
async fn rechazo_exige_motivo_y_el_solicitante_lo_ve(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let (supervisor_id, cookie_supervisor) = persona_con_sesion(&pool, &app, "sup@empresa.com", Rol::Supervisor, None).await;
    let dep = departamento(&pool, "Ventas", Some(supervisor_id), 2, 2).await;
    let (_, cookie) = persona_con_sesion(&pool, &app, "col@empresa.com", Rol::Colaborador, Some(dep)).await;
    let (_, creada) = pedir_vacaciones(&app, &cookie, "2027-03-01", "2027-03-02").await;
    let id = id_de(&creada);

    let (estado, json) = decidir(&app, &cookie_supervisor, id, "rechazar", json!({"motivo": "  "})).await;
    assert_eq!((estado, json["error"].as_str()), (StatusCode::BAD_REQUEST, Some("motivo_obligatorio")));
    assert_eq!(json["mensaje"], "Escribe el motivo del rechazo (máximo 300 caracteres).");
    let largo = "a".repeat(301);
    let (estado, _) = decidir(&app, &cookie_supervisor, id, "rechazar", json!({"motivo": largo})).await;
    assert_eq!(estado, StatusCode::BAD_REQUEST);

    let (estado, json) = decidir(&app, &cookie_supervisor, id, "rechazar", json!({"motivo": " Cubrimos ese equipo "})).await;
    assert_eq!((estado, json["estado"].as_str()), (StatusCode::OK, Some("rechazada")));
    let (_, _, mias) = pedir(&app, "GET", "/api/solicitudes/mias", Some(&cookie), None).await;
    assert_eq!(mias[0]["motivo_rechazo"], "Cubrimos ese equipo");
    let (nuevo, actor) = ultimo_evento(&pool, "solicitud_rechazada").await;
    assert_eq!((nuevo.unwrap()["estado"].as_str().map(str::to_string), actor), (Some("rechazada".into()), Some(supervisor_id)));
}

#[sqlx::test]
async fn aprobar_el_ultimo_cupo_devuelve_a_las_que_compiten(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let (supervisor_id, cookie_supervisor) = persona_con_sesion(&pool, &app, "sup@empresa.com", Rol::Supervisor, None).await;
    let dep = departamento(&pool, "Ventas", Some(supervisor_id), 1, 1).await;
    let (_, cookie_rrhh) = persona_con_sesion(&pool, &app, "rrhh@empresa.com", Rol::Rrhh, None).await;
    let (_, cookie_a) = persona_con_sesion(&pool, &app, "a@empresa.com", Rol::Colaborador, Some(dep)).await;
    let (_, cookie_b) = persona_con_sesion(&pool, &app, "b@empresa.com", Rol::Colaborador, Some(dep)).await;
    let (_, cookie_c) = persona_con_sesion(&pool, &app, "c@empresa.com", Rol::Colaborador, Some(dep)).await;
    let cita = tipo_permiso(&pool, "Cita médica").await;
    let (_, a) = pedir_vacaciones(&app, &cookie_a, "2027-03-01", "2027-03-05").await;
    let (_, b) = pedir_permiso_de_dia(&app, &cookie_b, cita, "2027-03-03").await;
    let (_, c) = pedir_vacaciones(&app, &cookie_c, "2027-03-08", "2027-03-08").await;
    for solicitud in [&a, &b, &c] {
        let (estado, _) = decidir(&app, &cookie_supervisor, id_de(solicitud), "aprobar-supervisor", json!({})).await;
        assert_eq!(estado, StatusCode::OK);
    }

    let (estado, json) = decidir(&app, &cookie_rrhh, id_de(&a), "aprobar-rrhh", json!({})).await;
    assert_eq!((estado, json["estado"].as_str()), (StatusCode::OK, Some("aprobada")));
    assert_eq!(estado_en_base(&pool, id_de(&b)).await, "devuelta");
    assert_eq!(
        mensaje_de_devolucion(&pool, id_de(&b)).await.as_deref(),
        Some("El día 03/03/2027 ya no está disponible en tu departamento. Ajusta las fechas y vuelve a enviarla.")
    );
    assert_eq!(estado_en_base(&pool, id_de(&c)).await, "pendiente_rrhh");
    let (nuevo, _) = ultimo_evento(&pool, "solicitud_devuelta").await;
    assert_eq!(nuevo.unwrap()["estado"], "devuelta");
}

#[sqlx::test]
async fn con_limite_dos_nadie_se_devuelve(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let dep = departamento(&pool, "Ventas", None, 2, 2).await;
    let (_, cookie_rrhh) = persona_con_sesion(&pool, &app, "rrhh@empresa.com", Rol::Rrhh, None).await;
    let (_, cookie_a) = persona_con_sesion(&pool, &app, "a@empresa.com", Rol::Colaborador, Some(dep)).await;
    let (_, cookie_b) = persona_con_sesion(&pool, &app, "b@empresa.com", Rol::Colaborador, Some(dep)).await;
    let cita = tipo_permiso(&pool, "Cita médica").await;
    let (_, a) = pedir_vacaciones(&app, &cookie_a, "2027-03-01", "2027-03-05").await;
    let (_, b) = pedir_permiso_de_dia(&app, &cookie_b, cita, "2027-03-03").await;
    let (estado, _) = decidir(&app, &cookie_rrhh, id_de(&a), "aprobar-rrhh", json!({})).await;
    assert_eq!(estado, StatusCode::OK);
    assert_eq!(estado_en_base(&pool, id_de(&b)).await, "pendiente_rrhh");
    let (estado, _) = decidir(&app, &cookie_rrhh, id_de(&b), "aprobar-rrhh", json!({})).await;
    assert_eq!(estado, StatusCode::OK);
}

#[sqlx::test]
async fn franja_llena_devuelve_solo_permisos_por_horas_de_esa_franja(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let dep = departamento(&pool, "Ventas", None, 3, 1).await;
    let (_, cookie_rrhh) = persona_con_sesion(&pool, &app, "rrhh@empresa.com", Rol::Rrhh, None).await;
    let (_, cookie_a) = persona_con_sesion(&pool, &app, "a@empresa.com", Rol::Colaborador, Some(dep)).await;
    let (_, cookie_b) = persona_con_sesion(&pool, &app, "b@empresa.com", Rol::Colaborador, Some(dep)).await;
    let (_, cookie_c) = persona_con_sesion(&pool, &app, "c@empresa.com", Rol::Colaborador, Some(dep)).await;
    let cita = tipo_permiso(&pool, "Cita médica").await;
    let (_, a) = pedir_permiso_por_horas(&app, &cookie_a, cita, "2027-03-02", "09:00", "10:00").await;
    let (_, b) = pedir_permiso_por_horas(&app, &cookie_b, cita, "2027-03-02", "09:30", "11:00").await;
    let (_, c) = pedir_vacaciones(&app, &cookie_c, "2027-03-02", "2027-03-02").await;

    let (estado, _) = decidir(&app, &cookie_rrhh, id_de(&a), "aprobar-rrhh", json!({})).await;
    assert_eq!(estado, StatusCode::OK);
    assert_eq!(estado_en_base(&pool, id_de(&b)).await, "devuelta");
    assert_eq!(
        mensaje_de_devolucion(&pool, id_de(&b)).await.as_deref(),
        Some("La franja de las 09:30 del 02/03/2027 ya no está disponible en tu departamento. Ajusta las horas y vuelve a enviarla.")
    );
    assert_eq!(estado_en_base(&pool, id_de(&c)).await, "pendiente_rrhh");
}

#[sqlx::test]
async fn franja_llena_en_el_tercer_dia_devuelve_el_permiso_de_varios_dias(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let dep = departamento(&pool, "Ventas", None, 3, 1).await;
    let (_, cookie_rrhh) = persona_con_sesion(&pool, &app, "rrhh@empresa.com", Rol::Rrhh, None).await;
    let (_, cookie_a) = persona_con_sesion(&pool, &app, "a@empresa.com", Rol::Colaborador, Some(dep)).await;
    let (_, cookie_b) = persona_con_sesion(&pool, &app, "b@empresa.com", Rol::Colaborador, Some(dep)).await;
    let cita = tipo_permiso(&pool, "Cita médica").await;
    // B pide de lunes a viernes; A pide solo el miércoles (tercer día de B) a la misma hora.
    let (estado, b) =
        pedir_permiso_por_horas_entre(&app, &cookie_b, cita, ("2027-03-01", "2027-03-05"), ("09:00", "10:00")).await;
    assert_eq!(estado, StatusCode::CREATED, "{b}");
    let (_, a) = pedir_permiso_por_horas(&app, &cookie_a, cita, "2027-03-03", "09:00", "10:00").await;

    let (estado, _) = decidir(&app, &cookie_rrhh, id_de(&a), "aprobar-rrhh", json!({})).await;
    assert_eq!(estado, StatusCode::OK);
    assert_eq!(estado_en_base(&pool, id_de(&b)).await, "devuelta");
    assert_eq!(
        mensaje_de_devolucion(&pool, id_de(&b)).await.as_deref(),
        Some("La franja de las 09:00 del 03/03/2027 ya no está disponible en tu departamento. Ajusta las horas y vuelve a enviarla.")
    );
}

#[sqlx::test]
async fn rrhh_no_puede_aprobar_por_encima_del_limite(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let dep = departamento(&pool, "Ventas", None, 1, 1).await;
    let (_, cookie_rrhh) = persona_con_sesion(&pool, &app, "rrhh@empresa.com", Rol::Rrhh, None).await;
    let (_, cookie_a) = persona_con_sesion(&pool, &app, "a@empresa.com", Rol::Colaborador, Some(dep)).await;
    let (_, cookie_b) = persona_con_sesion(&pool, &app, "b@empresa.com", Rol::Colaborador, Some(dep)).await;
    let (_, a) = pedir_vacaciones(&app, &cookie_a, "2027-03-03", "2027-03-03").await;
    let (_, b) = pedir_vacaciones(&app, &cookie_b, "2027-03-03", "2027-03-03").await;
    decidir(&app, &cookie_rrhh, id_de(&a), "aprobar-rrhh", json!({})).await;
    // Se deja a la otra pendiente por SQL directo, como si la devolución no hubiera ocurrido.
    sqlx::query("UPDATE solicitudes SET estado = 'pendiente_rrhh' WHERE id = ?")
        .bind(id_de(&b))
        .execute(&pool)
        .await
        .unwrap();
    let (estado, json) = decidir(&app, &cookie_rrhh, id_de(&b), "aprobar-rrhh", json!({})).await;
    assert_eq!((estado, json["error"].as_str()), (StatusCode::CONFLICT, Some("cupo_lleno")));
    assert_eq!(json["mensaje"], "No se puede aprobar: el día 03/03/2027 ya alcanzó el límite del departamento.");
    assert_eq!(estado_en_base(&pool, id_de(&b)).await, "pendiente_rrhh");
}

#[sqlx::test]
async fn bandeja_rrhh_en_orden_de_llegada_con_aviso_total(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let dep = departamento(&pool, "Ventas", None, 5, 5).await;
    let (_, cookie_rrhh) = persona_con_sesion(&pool, &app, "rrhh@empresa.com", Rol::Rrhh, Some(dep)).await;
    let (_, cookie_rrhh_2) = persona_con_sesion(&pool, &app, "rrhh2@empresa.com", Rol::Rrhh, Some(dep)).await;
    let (_, cookie_1) = persona_con_sesion(&pool, &app, "c1@empresa.com", Rol::Colaborador, Some(dep)).await;
    let (_, cookie_2) = persona_con_sesion(&pool, &app, "c2@empresa.com", Rol::Colaborador, Some(dep)).await;
    let (_, cookie_3) = persona_con_sesion(&pool, &app, "c3@empresa.com", Rol::Colaborador, Some(dep)).await;
    let cita = tipo_permiso(&pool, "Cita médica").await;
    let (estado, _) = pedir_vacaciones(&app, &cookie_rrhh, "2027-03-03", "2027-03-03").await;
    assert_eq!(estado, StatusCode::CREATED);
    let (estado, _) = pedir_permiso_por_horas(&app, &cookie_rrhh_2, cita, "2027-03-03", "09:00", "10:00").await;
    assert_eq!(estado, StatusCode::CREATED);
    let (_, primera) = pedir_vacaciones(&app, &cookie_1, "2027-03-10", "2027-03-10").await;
    let (_, segunda) = pedir_vacaciones(&app, &cookie_2, "2027-03-11", "2027-03-11").await;
    let (_, tercera) = pedir_vacaciones(&app, &cookie_3, "2027-03-03", "2027-03-03").await;

    let (estado, _, bandeja) = pedir(&app, "GET", "/api/solicitudes/bandeja-rrhh", Some(&cookie_rrhh), None).await;
    assert_eq!(estado, StatusCode::OK);
    let filas = bandeja.as_array().unwrap();
    assert_eq!(filas.iter().map(id_de).collect::<Vec<_>>(), vec![id_de(&primera), id_de(&segunda), id_de(&tercera)]);
    assert_eq!(filas.iter().map(|fila| fila["orden_de_llegada"].as_u64().unwrap()).collect::<Vec<_>>(), vec![1, 2, 3]);
    assert_eq!(filas[0]["aviso_total"]["personas"], 1);
    assert_eq!(filas[2]["aviso_total"]["personas"], 3);
    assert_eq!(filas[2]["aviso_total"]["fecha"], "2027-03-03");
    assert_eq!(filas[2]["solicitante"]["nombre_completo"], "Ana Prueba");
}

#[sqlx::test]
async fn huerfanas_sin_supervisor_las_decide_rrhh(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let (supervisor_id, _) = persona_con_sesion(&pool, &app, "sup@empresa.com", Rol::Supervisor, None).await;
    let dep = departamento(&pool, "Ventas", Some(supervisor_id), 2, 2).await;
    let (_, cookie_rrhh) = persona_con_sesion(&pool, &app, "rrhh@empresa.com", Rol::Rrhh, None).await;
    let (_, cookie) = persona_con_sesion(&pool, &app, "col@empresa.com", Rol::Colaborador, Some(dep)).await;
    let (_, creada) = pedir_vacaciones(&app, &cookie, "2027-03-01", "2027-03-02").await;
    let id = id_de(&creada);
    let (_, _, bandeja) = pedir(&app, "GET", "/api/solicitudes/bandeja-rrhh", Some(&cookie_rrhh), None).await;
    assert_eq!(bandeja, json!([]));
    let (estado, _) = decidir(&app, &cookie_rrhh, id, "aprobar-rrhh", json!({})).await;
    assert_eq!(estado, StatusCode::CONFLICT);

    sqlx::query("UPDATE departamentos SET supervisor_id = NULL WHERE id = ?").bind(dep).execute(&pool).await.unwrap();
    let (_, _, bandeja) = pedir(&app, "GET", "/api/solicitudes/bandeja-rrhh", Some(&cookie_rrhh), None).await;
    assert_eq!(bandeja.as_array().unwrap().iter().map(id_de).collect::<Vec<_>>(), vec![id]);
    let (estado, json) = decidir(&app, &cookie_rrhh, id, "aprobar-rrhh", json!({})).await;
    assert_eq!((estado, json["estado"].as_str()), (StatusCode::OK, Some("aprobada")));
}

#[sqlx::test]
async fn dos_aprobaciones_simultaneas_sobre_el_ultimo_cupo(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let dep = departamento(&pool, "Ventas", None, 1, 1).await;
    let (_, cookie_rrhh_1) = persona_con_sesion(&pool, &app, "rrhh1@empresa.com", Rol::Rrhh, None).await;
    let (_, cookie_rrhh_2) = persona_con_sesion(&pool, &app, "rrhh2@empresa.com", Rol::Rrhh, None).await;
    let (_, cookie_a) = persona_con_sesion(&pool, &app, "a@empresa.com", Rol::Colaborador, Some(dep)).await;
    let (_, cookie_b) = persona_con_sesion(&pool, &app, "b@empresa.com", Rol::Colaborador, Some(dep)).await;

    for dia in ["2027-03-01", "2027-03-02", "2027-03-03", "2027-03-04", "2027-03-05"] {
        let (_, a) = pedir_vacaciones(&app, &cookie_a, dia, dia).await;
        let (_, b) = pedir_vacaciones(&app, &cookie_b, dia, dia).await;
        let ((estado_a, _), (estado_b, _)) = tokio::join!(
            decidir(&app, &cookie_rrhh_1, id_de(&a), "aprobar-rrhh", json!({})),
            decidir(&app, &cookie_rrhh_2, id_de(&b), "aprobar-rrhh", json!({})),
        );
        let mut estados = [estado_a, estado_b];
        estados.sort();
        assert_eq!(estados, [StatusCode::OK, StatusCode::CONFLICT], "día {dia}");
        let (aprobadas,): (i64,) = sqlx::query_as(
            "SELECT COUNT(*) FROM solicitudes s JOIN cupos_solicitud c ON c.solicitud_id = s.id \
             WHERE s.estado = 'aprobada' AND c.fecha = ?",
        )
        .bind(dia)
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(aprobadas, 1, "día {dia}");
        let estados_en_base = [estado_en_base(&pool, id_de(&a)).await, estado_en_base(&pool, id_de(&b)).await];
        assert!(
            estados_en_base.contains(&"aprobada".to_string()) && estados_en_base.contains(&"devuelta".to_string()),
            "día {dia}: {estados_en_base:?}"
        );
    }
}

/// Asciende a la persona a supervisor y RRHH la nombra supervisora de su propio departamento.
async fn nombrar_supervisora_a_la_solicitante(pool: &MySqlPool, persona_id: u64, departamento_id: u64) {
    sqlx::query("UPDATE usuarios SET rol = 'supervisor' WHERE id = ?").bind(persona_id).execute(pool).await.unwrap();
    sqlx::query("UPDATE departamentos SET supervisor_id = ? WHERE id = ?")
        .bind(persona_id)
        .bind(departamento_id)
        .execute(pool)
        .await
        .unwrap();
}

#[sqlx::test]
async fn si_el_supervisor_del_departamento_es_el_solicitante_decide_rrhh(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let (supervisor_id, _) = persona_con_sesion(&pool, &app, "sup@empresa.com", Rol::Supervisor, None).await;
    let dep = departamento(&pool, "Ventas", Some(supervisor_id), 2, 2).await;
    let (_, cookie_rrhh) = persona_con_sesion(&pool, &app, "rrhh@empresa.com", Rol::Rrhh, None).await;
    let (colaborador_id, cookie) = persona_con_sesion(&pool, &app, "col@empresa.com", Rol::Colaborador, Some(dep)).await;
    let (_, creada) = pedir_vacaciones(&app, &cookie, "2027-03-01", "2027-03-02").await;
    let id = id_de(&creada);
    assert_eq!(estado_en_base(&pool, id).await, "pendiente_supervisor");
    nombrar_supervisora_a_la_solicitante(&pool, colaborador_id, dep).await;

    let (_, _, bandeja) = pedir(&app, "GET", "/api/solicitudes/bandeja-rrhh", Some(&cookie_rrhh), None).await;
    assert_eq!(bandeja.as_array().unwrap().iter().map(id_de).collect::<Vec<_>>(), vec![id]);
    let (estado, json) = decidir(&app, &cookie_rrhh, id, "aprobar-rrhh", json!({})).await;
    assert_eq!((estado, json["estado"].as_str()), (StatusCode::OK, Some("aprobada")));
}

#[sqlx::test]
async fn si_el_supervisor_del_departamento_es_el_solicitante_rrhh_tambien_rechaza(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let (supervisor_id, _) = persona_con_sesion(&pool, &app, "sup@empresa.com", Rol::Supervisor, None).await;
    let dep = departamento(&pool, "Ventas", Some(supervisor_id), 2, 2).await;
    let (_, cookie_rrhh) = persona_con_sesion(&pool, &app, "rrhh@empresa.com", Rol::Rrhh, None).await;
    let (colaborador_id, cookie) = persona_con_sesion(&pool, &app, "col@empresa.com", Rol::Colaborador, Some(dep)).await;
    let (_, creada) = pedir_vacaciones(&app, &cookie, "2027-03-01", "2027-03-02").await;
    let id = id_de(&creada);
    nombrar_supervisora_a_la_solicitante(&pool, colaborador_id, dep).await;

    let (estado, json) = decidir(&app, &cookie_rrhh, id, "rechazar", json!({"motivo": "No por ahora"})).await;
    assert_eq!((estado, json["estado"].as_str()), (StatusCode::OK, Some("rechazada")));
}

// ---- Advertencia de saldo en las bandejas (rebanada 3) ----

/// Fija la fecha de ingreso `dias_atras` días antes de hoy.
async fn fijar_ingreso(pool: &MySqlPool, id: u64, dias_atras: i64) {
    sqlx::query("UPDATE usuarios SET fecha_ingreso = ? WHERE id = ?")
        .bind(gestio_api::fechas::hoy_en_panama() - chrono::Duration::days(dias_atras))
        .bind(id)
        .execute(pool)
        .await
        .expect("fijar ingreso");
}

/// Disponibles (texto) de `GET /api/saldo/mio`.
async fn disponibles_de(app: &axum::Router, cookie: &str) -> (Value, Value) {
    let (_, _, json) = pedir(app, "GET", "/api/saldo/mio", Some(cookie), None).await;
    (json["saldo"]["disponibles"].clone(), json["saldo"]["disponibles_enteros"].clone())
}

#[sqlx::test]
async fn supervisor_ve_aviso_de_saldo_negativo(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let (supervisor_id, cookie_supervisor) = persona_con_sesion(&pool, &app, "sup@empresa.com", Rol::Supervisor, None).await;
    let dep = departamento(&pool, "Ventas", Some(supervisor_id), 2, 2).await;
    let (colaborador_id, cookie) = persona_con_sesion(&pool, &app, "col@empresa.com", Rol::Colaborador, Some(dep)).await;
    // 95 días desde el ingreso son 8.63 días acumulados; 2027-03-01..15 son 15 días calendario.
    fijar_ingreso(&pool, colaborador_id, 95).await;
    pedir_vacaciones(&app, &cookie, "2027-03-01", "2027-03-15").await;
    let (_, _, bandeja) = pedir(&app, "GET", "/api/solicitudes/bandeja-supervisor", Some(&cookie_supervisor), None).await;
    assert_eq!(bandeja.as_array().unwrap().len(), 1);
    assert_eq!(
        bandeja[0]["aviso_saldo"],
        json!({"saldo_actual": 8, "dias_solicitados": 15, "saldo_resultante": -7, "negativo": true})
    );
    // La solicitud sigue con todos sus campos de siempre (aplanada junto al aviso).
    assert_eq!(bandeja[0]["estado"], "pendiente_supervisor");
    assert_eq!(bandeja[0]["solicitante"]["id"], colaborador_id);
}

#[sqlx::test]
async fn rrhh_ve_aviso_de_saldo(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let dep = departamento(&pool, "Ventas", None, 2, 2).await;
    let (_, cookie_rrhh) = persona_con_sesion(&pool, &app, "rrhh@empresa.com", Rol::Rrhh, None).await;
    let (colaborador_id, cookie) = persona_con_sesion(&pool, &app, "col@empresa.com", Rol::Colaborador, Some(dep)).await;
    fijar_ingreso(&pool, colaborador_id, 330).await;
    pedir_vacaciones(&app, &cookie, "2027-03-01", "2027-03-07").await;
    let (_, _, bandeja) = pedir(&app, "GET", "/api/solicitudes/bandeja-rrhh", Some(&cookie_rrhh), None).await;
    assert_eq!(
        bandeja[0]["aviso_saldo"],
        json!({"saldo_actual": 30, "dias_solicitados": 7, "saldo_resultante": 23, "negativo": false})
    );
    assert!(bandeja[0]["aviso_total"].is_null() || bandeja[0]["aviso_total"].is_object());
}

#[sqlx::test]
async fn permiso_no_trae_aviso_de_saldo(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let (supervisor_id, cookie_supervisor) = persona_con_sesion(&pool, &app, "sup@empresa.com", Rol::Supervisor, None).await;
    let dep_con = departamento(&pool, "Ventas", Some(supervisor_id), 2, 2).await;
    let dep_sin = departamento(&pool, "Bodega", None, 2, 2).await;
    let (_, cookie_rrhh) = persona_con_sesion(&pool, &app, "rrhh@empresa.com", Rol::Rrhh, None).await;
    let (_, cookie_a) = persona_con_sesion(&pool, &app, "a@empresa.com", Rol::Colaborador, Some(dep_con)).await;
    let (_, cookie_b) = persona_con_sesion(&pool, &app, "b@empresa.com", Rol::Colaborador, Some(dep_sin)).await;
    let cita = tipo_permiso(&pool, "Cita médica").await;
    pedir_permiso_de_dia(&app, &cookie_a, cita, "2027-03-02").await;
    pedir_permiso_de_dia(&app, &cookie_b, cita, "2027-03-03").await;
    let (_, _, sup) = pedir(&app, "GET", "/api/solicitudes/bandeja-supervisor", Some(&cookie_supervisor), None).await;
    let (_, _, rrhh) = pedir(&app, "GET", "/api/solicitudes/bandeja-rrhh", Some(&cookie_rrhh), None).await;
    for bandeja in [sup, rrhh] {
        assert_eq!(bandeja.as_array().unwrap().len(), 1);
        assert!(bandeja[0].as_object().unwrap().contains_key("aviso_saldo"));
        assert!(bandeja[0]["aviso_saldo"].is_null());
    }
}

#[sqlx::test]
async fn aprobar_con_saldo_negativo_se_permite(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let (supervisor_id, cookie_supervisor) = persona_con_sesion(&pool, &app, "sup@empresa.com", Rol::Supervisor, None).await;
    let dep = departamento(&pool, "Ventas", Some(supervisor_id), 2, 2).await;
    let (_, cookie_rrhh) = persona_con_sesion(&pool, &app, "rrhh@empresa.com", Rol::Rrhh, None).await;
    let (colaborador_id, cookie) = persona_con_sesion(&pool, &app, "col@empresa.com", Rol::Colaborador, Some(dep)).await;
    fijar_ingreso(&pool, colaborador_id, 95).await;
    let (_, creada) = pedir_vacaciones(&app, &cookie, "2027-03-01", "2027-03-15").await;
    let id = id_de(&creada);
    let (estado, _) = decidir(&app, &cookie_supervisor, id, "aprobar-supervisor", json!({})).await;
    assert_eq!(estado, StatusCode::OK);
    let (estado, json) = decidir(&app, &cookie_rrhh, id, "aprobar-rrhh", json!({})).await;
    assert_eq!((estado, json["estado"].as_str()), (StatusCode::OK, Some("aprobada")));
    // 8.64 acumulados − 15 tomados = −6.36 (el saldo queda negativo, nada lo bloquea).
    assert_eq!(disponibles_de(&app, &cookie).await, (json!("-6.36"), json!(-7)));
}

#[sqlx::test]
async fn rrhh_se_autoaprueba_con_saldo_negativo(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let dep = departamento(&pool, "Ventas", None, 2, 2).await;
    let (rrhh_id, cookie_rrhh) = persona_con_sesion(&pool, &app, "rrhh@empresa.com", Rol::Rrhh, Some(dep)).await;
    fijar_ingreso(&pool, rrhh_id, 22).await;
    let (estado, json) = pedir_vacaciones(&app, &cookie_rrhh, "2027-03-01", "2027-03-05").await;
    assert_eq!((estado, json["estado"].as_str()), (StatusCode::CREATED, Some("aprobada")));
    // 22 días = 2 acumulados − 5 tomados = −3.
    assert_eq!(disponibles_de(&app, &cookie_rrhh).await, (json!("-3"), json!(-3)));
}
