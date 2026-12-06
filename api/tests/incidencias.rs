//! Pruebas de la API de ausencias y tardanzas: registro, decisión de RRHH, listas por rol y choques con
//! vacaciones y permisos. Patrón: pruebas de integración contra MariaDB real (`#[sqlx::test]`) sin red.
//! Los hechos se registran en el pasado, con fechas relativas a hoy (siempre laborables y no feriadas).

mod comun;

use axum::http::StatusCode;
use chrono::Duration;
use gestio_api::fechas::hoy_en_panama;
use gestio_api::roles::Rol;
use serde_json::{json, Value};
use sqlx::MySqlPool;

use comun::registros::{
    decidir, dias_laborables_anteriores, enviar, es_entre_semana, feriados, insertar_ausencia,
    insertar_permiso_por_horas, insertar_permiso_por_horas_aprobado, insertar_permiso_por_horas_de_varios_dias, insertar_solicitud_de_dias, listar, motivo, registrar_ausencia, registrar_tardanza,
    ultimo_dia_laborable, ultimo_sabado,
};
use comun::solicitudes::{departamento, persona_con_sesion, ultimo_evento};
use comun::{app_de_prueba, pedir};

/// Personas de las pruebas: un departamento con supervisor, un colaborador, RRHH y el motivo "Enfermedad".
struct Escenario {
    app: axum::Router,
    dep: u64,
    supervisor: (u64, String),
    rrhh: (u64, String),
    colaborador: (u64, String),
    enfermedad: u64,
}

/// Arma el escenario base.
async fn escenario(pool: &MySqlPool) -> Escenario {
    let app = app_de_prueba(pool.clone()).await;
    let supervisor = persona_con_sesion(pool, &app, "sup@empresa.com", Rol::Supervisor, None).await;
    let dep = departamento(pool, "Ventas", Some(supervisor.0), 5, 5).await;
    sqlx::query("UPDATE usuarios SET departamento_id = ? WHERE id = ?")
        .bind(dep)
        .bind(supervisor.0)
        .execute(pool)
        .await
        .expect("ubicar supervisor");
    let dep_rrhh = departamento(pool, "Gestion Humana", None, 5, 5).await;
    let rrhh = persona_con_sesion(pool, &app, "rrhh@empresa.com", Rol::Rrhh, Some(dep_rrhh)).await;
    let colaborador = persona_con_sesion(pool, &app, "col@empresa.com", Rol::Colaborador, Some(dep)).await;
    let enfermedad = motivo(pool, "Enfermedad").await;
    Escenario { app, dep, supervisor, rrhh, colaborador, enfermedad }
}

/// Id de la incidencia devuelta por la API.
fn id_de(incidencia: &Value) -> u64 {
    incidencia["id"].as_u64().expect("id de incidencia")
}

/// Código de error de una respuesta.
fn codigo(json: &Value) -> &str {
    json["error"].as_str().unwrap_or("")
}

/// Estado guardado en la base de una incidencia.
async fn estado_en_base(pool: &MySqlPool, id: u64) -> String {
    let (estado,): (String,) = sqlx::query_as("SELECT estado FROM incidencias WHERE id = ?")
        .bind(id)
        .fetch_one(pool)
        .await
        .expect("estado de la incidencia");
    estado
}

#[sqlx::test]
async fn colaborador_registra_ausencia_y_rrhh_la_justifica(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let dia = ultimo_dia_laborable(&pool).await;
    let (estado, creada) = registrar_ausencia(&e.app, &e.colaborador.1, dia, dia, e.enfermedad).await;
    assert_eq!(estado, StatusCode::CREATED);
    assert_eq!(creada["tipo"], "ausencia");
    assert_eq!(creada["estado"], "registrada");
    assert_eq!(creada["dias"], json!([dia.to_string()]));
    assert_eq!(creada["motivo"], "Enfermedad");
    assert_eq!(creada["persona"]["id"], e.colaborador.0);
    assert_eq!(creada["departamento"]["nombre"], "Ventas");
    assert_eq!(creada["registrada_por"]["id"], e.colaborador.0);
    assert_eq!(creada["hora_llegada"], Value::Null);
    let (nuevo, actor) = ultimo_evento(&pool, "incidencia_registrada").await;
    assert_eq!(nuevo.unwrap()["estado"], "registrada");
    assert_eq!(actor, Some(e.colaborador.0));

    let (estado, decidida) = decidir(&e.app, &e.rrhh.1, id_de(&creada), "justificada").await;
    assert_eq!(estado, StatusCode::OK);
    assert_eq!(decidida["estado"], "justificada");
    let (nuevo, actor) = ultimo_evento(&pool, "incidencia_decidida").await;
    assert_eq!(nuevo.unwrap()["estado"], "justificada");
    assert_eq!(actor, Some(e.rrhh.0));
}

#[sqlx::test]
async fn rrhh_marca_injustificada(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let dia = ultimo_dia_laborable(&pool).await;
    let (_, creada) = registrar_ausencia(&e.app, &e.colaborador.1, dia, dia, e.enfermedad).await;
    let (estado, decidida) = decidir(&e.app, &e.rrhh.1, id_de(&creada), "injustificada").await;
    assert_eq!(estado, StatusCode::OK);
    assert_eq!(decidida["estado"], "injustificada");
    assert_eq!(estado_en_base(&pool, id_de(&creada)).await, "injustificada");
}

#[sqlx::test]
async fn ausencia_salta_fines_de_semana_y_feriados(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let hoy = hoy_en_panama();
    let (inicio, fin) = (hoy - Duration::days(10), hoy - Duration::days(1));
    let ya_feriados = feriados(&pool).await;
    let feriado = inicio
        .iter_days()
        .find(|dia| es_entre_semana(*dia) && !ya_feriados.contains(dia))
        .expect("un día de semana que no sea feriado");
    sqlx::query("INSERT INTO feriados (fecha, nombre, activo, precargado, creado_en, actualizado_en) VALUES (?, 'Prueba', TRUE, FALSE, UTC_TIMESTAMP(3), UTC_TIMESTAMP(3))")
        .bind(feriado)
        .execute(&pool)
        .await
        .expect("feriado de prueba");
    let feriados = feriados(&pool).await;
    let esperados: Vec<String> = inicio
        .iter_days()
        .take_while(|dia| *dia <= fin)
        .filter(|dia| es_entre_semana(*dia) && !feriados.contains(dia))
        .map(|dia| dia.to_string())
        .collect();
    let (estado, creada) = registrar_ausencia(&e.app, &e.colaborador.1, inicio, fin, e.enfermedad).await;
    assert_eq!(estado, StatusCode::CREATED);
    assert_eq!(creada["dias"], json!(esperados));
    assert!(esperados.len() < 10 && !esperados.contains(&feriado.to_string()));
    assert_eq!(creada["fecha_inicio"], inicio.to_string());
    assert_eq!(creada["fecha_fin"], fin.to_string());
}

#[sqlx::test]
async fn rrhh_registra_en_nombre_y_queda_validada(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let dia = ultimo_dia_laborable(&pool).await;
    let cuerpo = json!({
        "tipo": "ausencia", "fecha_inicio": dia, "motivo_id": e.enfermedad,
        "persona_id": e.colaborador.0, "decision": "justificada"
    });
    let (estado, creada) = enviar(&e.app, &e.rrhh.1, cuerpo).await;
    assert_eq!(estado, StatusCode::CREATED);
    assert_eq!(creada["estado"], "justificada");
    assert_eq!(creada["persona"]["id"], e.colaborador.0);
    assert_eq!(creada["registrada_por"]["id"], e.rrhh.0);
    let filas: Vec<(Option<u64>, Option<u64>, String)> =
        sqlx::query_as("SELECT usuario_id, en_nombre_de, accion FROM auditoria WHERE entidad = 'incidencia' ORDER BY id")
            .fetch_all(&pool)
            .await
            .expect("auditoría");
    assert_eq!(
        filas,
        vec![
            (Some(e.rrhh.0), Some(e.colaborador.0), "incidencia_registrada".to_string()),
            (Some(e.rrhh.0), Some(e.colaborador.0), "incidencia_decidida".to_string()),
        ]
    );
}

#[sqlx::test]
async fn rrhh_registra_lo_propio_validado(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let dia = ultimo_dia_laborable(&pool).await;
    let cuerpo = json!({"tipo": "ausencia", "fecha_inicio": dia, "motivo_id": e.enfermedad, "decision": "injustificada"});
    let (estado, creada) = enviar(&e.app, &e.rrhh.1, cuerpo).await;
    assert_eq!(estado, StatusCode::CREATED);
    assert_eq!(creada["estado"], "injustificada");
    assert_eq!(creada["persona"]["id"], e.rrhh.0);
    let (en_nombre_de,): (Option<u64>,) =
        sqlx::query_as("SELECT en_nombre_de FROM auditoria WHERE accion = 'incidencia_registrada'")
            .fetch_one(&pool)
            .await
            .expect("auditoría");
    assert_eq!(en_nombre_de, None);

    let sin_decision = json!({"tipo": "ausencia", "fecha_inicio": dia, "motivo_id": e.enfermedad});
    let (estado, error) = enviar(&e.app, &e.rrhh.1, sin_decision).await;
    assert_eq!(estado, StatusCode::BAD_REQUEST);
    assert_eq!(codigo(&error), "decision_obligatoria");
}

#[sqlx::test]
async fn otro_rol_no_registra_por_otra_persona(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let dia = ultimo_dia_laborable(&pool).await;
    for cookie in [&e.colaborador.1, &e.supervisor.1] {
        let con_persona = json!({"tipo": "ausencia", "fecha_inicio": dia, "motivo_id": e.enfermedad, "persona_id": e.colaborador.0});
        let (estado, error) = enviar(&e.app, cookie, con_persona).await;
        assert_eq!((estado, codigo(&error)), (StatusCode::FORBIDDEN, "solo_rrhh"));
        let con_decision = json!({"tipo": "ausencia", "fecha_inicio": dia, "motivo_id": e.enfermedad, "decision": "justificada"});
        let (estado, error) = enviar(&e.app, cookie, con_decision).await;
        assert_eq!((estado, codigo(&error)), (StatusCode::FORBIDDEN, "solo_rrhh"));
    }
}

#[sqlx::test]
async fn rrhh_no_registra_a_gerencia_admin_ni_inactivos(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let dia = ultimo_dia_laborable(&pool).await;
    let (gerente, _) = persona_con_sesion(&pool, &e.app, "ger@empresa.com", Rol::Gerencia, Some(e.dep)).await;
    let (admin, _) = persona_con_sesion(&pool, &e.app, "adm@empresa.com", Rol::Admin, Some(e.dep)).await;
    let (inactivo, _) = persona_con_sesion(&pool, &e.app, "ina@empresa.com", Rol::Colaborador, Some(e.dep)).await;
    sqlx::query("UPDATE usuarios SET activo = FALSE WHERE id = ?").bind(inactivo).execute(&pool).await.expect("desactivar");
    for persona in [gerente, admin, inactivo, 999_999] {
        let cuerpo = json!({
            "tipo": "ausencia", "fecha_inicio": dia, "motivo_id": e.enfermedad,
            "persona_id": persona, "decision": "justificada"
        });
        let (estado, _) = enviar(&e.app, &e.rrhh.1, cuerpo).await;
        assert_eq!(estado, StatusCode::NOT_FOUND, "persona {persona}");
    }
}

#[sqlx::test]
async fn colaborador_no_decide_y_supervisor_no_decide(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let dia = ultimo_dia_laborable(&pool).await;
    let (_, creada) = registrar_ausencia(&e.app, &e.colaborador.1, dia, dia, e.enfermedad).await;
    for cookie in [&e.colaborador.1, &e.supervisor.1] {
        let (estado, _) = decidir(&e.app, cookie, id_de(&creada), "justificada").await;
        assert_eq!(estado, StatusCode::FORBIDDEN);
    }
    assert_eq!(estado_en_base(&pool, id_de(&creada)).await, "registrada");
}

#[sqlx::test]
async fn decidir_dos_veces_da_409(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let dia = ultimo_dia_laborable(&pool).await;
    let (_, creada) = registrar_ausencia(&e.app, &e.colaborador.1, dia, dia, e.enfermedad).await;
    let (primera, _) = decidir(&e.app, &e.rrhh.1, id_de(&creada), "justificada").await;
    assert_eq!(primera, StatusCode::OK);
    let (segunda, error) = decidir(&e.app, &e.rrhh.1, id_de(&creada), "injustificada").await;
    assert_eq!((segunda, codigo(&error)), (StatusCode::CONFLICT, "transicion_invalida"));
    assert_eq!(estado_en_base(&pool, id_de(&creada)).await, "justificada");
    let (inexistente, _) = decidir(&e.app, &e.rrhh.1, 999_999, "justificada").await;
    assert_eq!(inexistente, StatusCode::NOT_FOUND);
}

#[sqlx::test]
async fn quien_pasa_a_rrhh_no_decide_lo_propio(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let dia = ultimo_dia_laborable(&pool).await;
    let (_, creada) = registrar_ausencia(&e.app, &e.colaborador.1, dia, dia, e.enfermedad).await;
    sqlx::query("UPDATE usuarios SET rol = 'rrhh' WHERE id = ?").bind(e.colaborador.0).execute(&pool).await.expect("ascender");
    let (estado, error) = decidir(&e.app, &e.colaborador.1, id_de(&creada), "justificada").await;
    assert_eq!((estado, codigo(&error)), (StatusCode::CONFLICT, "registro_propio"));
    let (estado, _) = decidir(&e.app, &e.rrhh.1, id_de(&creada), "justificada").await;
    assert_eq!(estado, StatusCode::OK);
}

#[sqlx::test]
async fn ausencia_en_vacaciones_o_permiso_de_dia_da_409(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let dias = dias_laborables_anteriores(&pool, 3).await;
    insertar_solicitud_de_dias(&pool, e.colaborador.0, e.dep, "vacaciones", "aprobada", &dias[..2]).await;
    insertar_solicitud_de_dias(&pool, e.colaborador.0, e.dep, "permiso_dia", "aprobada", &dias[2..]).await;
    for dia in dias {
        let (estado, error) = registrar_ausencia(&e.app, &e.colaborador.1, dia, dia, e.enfermedad).await;
        assert_eq!((estado, codigo(&error)), (StatusCode::CONFLICT, "dia_ya_cubierto"), "día {dia}");
    }
}

#[sqlx::test]
async fn vacaciones_pendientes_sobre_una_ausencia_no_se_aprueban(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let dias = dias_laborables_anteriores(&pool, 2).await;
    let (estado, _) = registrar_ausencia(&e.app, &e.colaborador.1, dias[1], dias[1], e.enfermedad).await;
    assert_eq!(estado, StatusCode::CREATED);
    let vacaciones = insertar_solicitud_de_dias(&pool, e.colaborador.0, e.dep, "vacaciones", "pendiente_rrhh", &dias).await;
    let permiso = insertar_solicitud_de_dias(&pool, e.colaborador.0, e.dep, "permiso_dia", "pendiente_rrhh", &dias[1..]).await;
    for id in [vacaciones, permiso] {
        let ruta = format!("/api/solicitudes/{id}/aprobar-rrhh");
        let (estado, _, error) = pedir(&e.app, "POST", &ruta, Some(&e.rrhh.1), Some(json!({}))).await;
        assert_eq!((estado, codigo(&error)), (StatusCode::CONFLICT, "ausencia_registrada"));
        let (guardado,): (String,) =
            sqlx::query_as("SELECT estado FROM solicitudes WHERE id = ?").bind(id).fetch_one(&pool).await.expect("estado");
        assert_eq!(guardado, "pendiente_rrhh");
    }
}

/// Aprueba por RRHH una solicitud y devuelve (estado HTTP, código de error).
async fn aprobar_rrhh(e: &Escenario, id: u64) -> (StatusCode, String) {
    let ruta = format!("/api/solicitudes/{id}/aprobar-rrhh");
    let (estado, _, error) = pedir(&e.app, "POST", &ruta, Some(&e.rrhh.1), Some(json!({}))).await;
    (estado, codigo(&error).to_string())
}

#[sqlx::test]
async fn vacaciones_pendientes_sobre_una_tardanza_no_se_aprueban(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let dias = dias_laborables_anteriores(&pool, 2).await;
    let (estado, _) = registrar_tardanza(&e.app, &e.colaborador.1, dias[1], "09:30", e.enfermedad).await;
    assert_eq!(estado, StatusCode::CREATED);
    let vacaciones = insertar_solicitud_de_dias(&pool, e.colaborador.0, e.dep, "vacaciones", "pendiente_rrhh", &dias).await;
    let permiso = insertar_solicitud_de_dias(&pool, e.colaborador.0, e.dep, "permiso_dia", "pendiente_rrhh", &dias[1..]).await;
    for id in [vacaciones, permiso] {
        assert_eq!(aprobar_rrhh(&e, id).await, (StatusCode::CONFLICT, "ausencia_registrada".to_string()));
    }
}

#[sqlx::test]
async fn permiso_por_horas_pendiente_sobre_la_tardanza_no_se_aprueba(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let dias = dias_laborables_anteriores(&pool, 2).await;
    // Tardanza de 08:00 a 09:30.
    registrar_tardanza(&e.app, &e.colaborador.1, dias[1], "09:30", e.enfermedad).await;
    let cruzado = insertar_permiso_por_horas(&pool, e.colaborador.0, e.dep, dias[1], "09:00", "10:00", "pendiente_rrhh").await;
    assert_eq!(aprobar_rrhh(&e, cruzado).await, (StatusCode::CONFLICT, "ausencia_registrada".to_string()));
    // Con una ausencia ese día tampoco.
    insertar_ausencia(&pool, e.colaborador.0, e.dep, dias[0]).await;
    let en_ausencia = insertar_permiso_por_horas(&pool, e.colaborador.0, e.dep, dias[0], "10:00", "11:00", "pendiente_rrhh").await;
    assert_eq!(aprobar_rrhh(&e, en_ausencia).await, (StatusCode::CONFLICT, "ausencia_registrada".to_string()));
}

#[sqlx::test]
async fn permiso_por_horas_que_no_se_cruza_con_la_tardanza_si_se_aprueba(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let dia = ultimo_dia_laborable(&pool).await;
    registrar_tardanza(&e.app, &e.colaborador.1, dia, "09:30", e.enfermedad).await;
    // Toca el borde (09:30) y otro más tarde: se permiten.
    for (desde, hasta) in [("09:30", "10:00"), ("11:00", "12:00")] {
        let id = insertar_permiso_por_horas(&pool, e.colaborador.0, e.dep, dia, desde, hasta, "pendiente_rrhh").await;
        assert_eq!(aprobar_rrhh(&e, id).await.0, StatusCode::OK, "{desde}-{hasta}");
    }
}

#[sqlx::test]
async fn no_se_piden_vacaciones_sobre_una_ausencia(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let hoy = hoy_en_panama();
    // Una ausencia de hoy: por la API si hoy es laborable; si no, insertada en la tabla.
    let hoy_laborable = es_entre_semana(hoy) && !feriados(&pool).await.contains(&hoy);
    if hoy_laborable {
        let (estado, _) = registrar_ausencia(&e.app, &e.colaborador.1, hoy, hoy, e.enfermedad).await;
        assert_eq!(estado, StatusCode::CREATED);
    } else {
        insertar_ausencia(&pool, e.colaborador.0, e.dep, hoy).await;
    }
    let cuerpo = json!({"tipo": "vacaciones", "fecha_inicio": hoy, "fecha_fin": hoy + Duration::days(2)});
    let (estado, _, error) = pedir(&e.app, "POST", "/api/solicitudes", Some(&e.colaborador.1), Some(cuerpo)).await;
    assert_eq!((estado, codigo(&error)), (StatusCode::CONFLICT, "ausencia_registrada"));
    if hoy_laborable {
        let cita = comun::solicitudes::tipo_permiso(&pool, "Cita médica").await;
        let (estado, error) = comun::solicitudes::pedir_permiso_de_dia(&e.app, &e.colaborador.1, cita, &hoy.to_string()).await;
        assert_eq!((estado, codigo(&error)), (StatusCode::CONFLICT, "ausencia_registrada"));
    }
}

#[sqlx::test]
async fn reenviar_sobre_una_ausencia_da_409(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let hoy = hoy_en_panama();
    let futuro = hoy + Duration::days(20);
    let (estado, _, creada) = pedir(
        &e.app,
        "POST",
        "/api/solicitudes",
        Some(&e.colaborador.1),
        Some(json!({"tipo": "vacaciones", "fecha_inicio": futuro, "fecha_fin": futuro + Duration::days(1)})),
    )
    .await;
    assert_eq!(estado, StatusCode::CREATED);
    let id = creada["id"].as_u64().expect("id");
    sqlx::query("UPDATE solicitudes SET estado = 'devuelta' WHERE id = ?").bind(id).execute(&pool).await.expect("devolver");
    insertar_ausencia(&pool, e.colaborador.0, e.dep, hoy).await;
    let cuerpo = json!({"tipo": "vacaciones", "fecha_inicio": hoy, "fecha_fin": hoy + Duration::days(2)});
    let (estado, _, error) = pedir(&e.app, "PUT", &format!("/api/solicitudes/{id}"), Some(&e.colaborador.1), Some(cuerpo)).await;
    assert_eq!((estado, codigo(&error)), (StatusCode::CONFLICT, "ausencia_registrada"));
}

#[sqlx::test]
async fn ausencia_y_aprobacion_a_la_vez_nunca_quedan_las_dos(pool: MySqlPool) {
    let e = escenario(&pool).await;
    for dia in dias_laborables_anteriores(&pool, 6).await {
        let vacaciones =
            insertar_solicitud_de_dias(&pool, e.colaborador.0, e.dep, "vacaciones", "pendiente_rrhh", &[dia]).await;
        let ruta = format!("/api/solicitudes/{vacaciones}/aprobar-rrhh");
        let ((registro, _), (aprobacion, _, _)) = tokio::join!(
            registrar_ausencia(&e.app, &e.colaborador.1, dia, dia, e.enfermedad),
            pedir(&e.app, "POST", &ruta, Some(&e.rrhh.1), Some(json!({}))),
        );
        let resultado = (registro, aprobacion);
        assert!(
            resultado == (StatusCode::CREATED, StatusCode::CONFLICT) || resultado == (StatusCode::CONFLICT, StatusCode::OK),
            "día {dia}: {resultado:?}"
        );
        sqlx::query("UPDATE solicitudes SET estado = 'cancelada' WHERE id = ?")
            .bind(vacaciones)
            .execute(&pool)
            .await
            .expect("cancelar");
    }
}

#[sqlx::test]
async fn dos_incidencias_el_mismo_dia_da_409(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let dia = ultimo_dia_laborable(&pool).await;
    let (primera, _) = registrar_ausencia(&e.app, &e.colaborador.1, dia, dia, e.enfermedad).await;
    assert_eq!(primera, StatusCode::CREATED);
    let (segunda, error) = registrar_ausencia(&e.app, &e.colaborador.1, dia, dia, e.enfermedad).await;
    assert_eq!((segunda, codigo(&error)), (StatusCode::CONFLICT, "incidencia_duplicada"));
    let (tercera, error) = registrar_tardanza(&e.app, &e.colaborador.1, dia, "09:30", e.enfermedad).await;
    assert_eq!((tercera, codigo(&error)), (StatusCode::CONFLICT, "incidencia_duplicada"));
}

#[sqlx::test]
async fn dos_a_la_vez_solo_entra_una(pool: MySqlPool) {
    let e = escenario(&pool).await;
    for dia in dias_laborables_anteriores(&pool, 5).await {
        let ((estado_a, _), (estado_b, _)) = tokio::join!(
            registrar_ausencia(&e.app, &e.colaborador.1, dia, dia, e.enfermedad),
            registrar_ausencia(&e.app, &e.colaborador.1, dia, dia, e.enfermedad),
        );
        let mut estados = [estado_a, estado_b];
        estados.sort();
        assert_eq!(estados, [StatusCode::CREATED, StatusCode::CONFLICT], "día {dia}");
    }
}

#[sqlx::test]
async fn tardanza_calcula_minutos(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let dia = ultimo_dia_laborable(&pool).await;
    let (estado, creada) = registrar_tardanza(&e.app, &e.colaborador.1, dia, "09:30", e.enfermedad).await;
    assert_eq!(estado, StatusCode::CREATED);
    assert_eq!(creada["tipo"], "tardanza");
    assert_eq!(creada["minutos"], 90);
    assert_eq!(creada["hora_llegada"], "09:30");
    assert_eq!(creada["dias"], json!([dia.to_string()]));
    let (estado, error) = registrar_tardanza(&e.app, &e.supervisor.1, dia, "07:30", e.enfermedad).await;
    assert_eq!((estado, codigo(&error)), (StatusCode::BAD_REQUEST, "hora_llegada_invalida"));
}

#[sqlx::test]
async fn tardanza_dentro_de_permiso_por_horas_da_409(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let dia = ultimo_dia_laborable(&pool).await;
    insertar_permiso_por_horas_aprobado(&pool, e.colaborador.0, e.dep, dia, "08:00", "09:00").await;
    let (estado, error) = registrar_tardanza(&e.app, &e.colaborador.1, dia, "08:30", e.enfermedad).await;
    assert_eq!((estado, codigo(&error)), (StatusCode::CONFLICT, "dia_ya_cubierto"));
    let (estado, creada) = registrar_tardanza(&e.app, &e.colaborador.1, dia, "09:30", e.enfermedad).await;
    assert_eq!(estado, StatusCode::CREATED);
    assert_eq!(creada["minutos"], 30);
}

#[sqlx::test]
async fn tardanza_en_dia_no_laborable(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let (estado, error) = registrar_tardanza(&e.app, &e.colaborador.1, ultimo_sabado(), "09:30", e.enfermedad).await;
    assert_eq!((estado, codigo(&error)), (StatusCode::BAD_REQUEST, "dia_no_laborable"));
    let (estado, error) = registrar_ausencia(&e.app, &e.colaborador.1, ultimo_sabado(), ultimo_sabado(), e.enfermedad).await;
    assert_eq!((estado, codigo(&error)), (StatusCode::BAD_REQUEST, "sin_dias_laborables"));
}

#[sqlx::test]
async fn supervisor_ve_solo_su_departamento(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let dias = dias_laborables_anteriores(&pool, 3).await;
    let otro_dep = departamento(&pool, "Soporte", None, 5, 5).await;
    let (_, cookie_otro) = persona_con_sesion(&pool, &e.app, "otro@empresa.com", Rol::Colaborador, Some(otro_dep)).await;
    registrar_ausencia(&e.app, &e.colaborador.1, dias[0], dias[0], e.enfermedad).await;
    registrar_tardanza(&e.app, &e.colaborador.1, dias[1], "09:30", e.enfermedad).await;
    registrar_ausencia(&e.app, &e.supervisor.1, dias[0], dias[0], e.enfermedad).await;
    registrar_ausencia(&e.app, &cookie_otro, dias[0], dias[0], e.enfermedad).await;

    let (estado, lista) = listar(&e.app, &e.supervisor.1, "departamento").await;
    assert_eq!(estado, StatusCode::OK);
    let personas: Vec<u64> = lista.as_array().unwrap().iter().map(|i| i["persona"]["id"].as_u64().unwrap()).collect();
    assert_eq!(personas, vec![e.colaborador.0, e.colaborador.0]);
    // De la más reciente a la más antigua.
    assert_eq!(lista[0]["tipo"], "tardanza");
    assert_eq!(lista[1]["tipo"], "ausencia");
    let (estado, _) = listar(&e.app, &e.colaborador.1, "departamento").await;
    assert_eq!(estado, StatusCode::FORBIDDEN);
    let (estado, _) = listar(&e.app, &e.rrhh.1, "departamento").await;
    assert_eq!(estado, StatusCode::FORBIDDEN);
}

#[sqlx::test]
async fn mias_solo_trae_las_propias(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let dias = dias_laborables_anteriores(&pool, 2).await;
    registrar_ausencia(&e.app, &e.colaborador.1, dias[0], dias[0], e.enfermedad).await;
    registrar_ausencia(&e.app, &e.supervisor.1, dias[1], dias[1], e.enfermedad).await;
    let (estado, lista) = listar(&e.app, &e.colaborador.1, "mias").await;
    assert_eq!(estado, StatusCode::OK);
    assert_eq!(lista.as_array().unwrap().len(), 1);
    assert_eq!(lista[0]["persona"]["id"], e.colaborador.0);
}

#[sqlx::test]
async fn pendientes_solo_rrhh(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let dias = dias_laborables_anteriores(&pool, 3).await;
    let (_, primera) = registrar_ausencia(&e.app, &e.colaborador.1, dias[1], dias[1], e.enfermedad).await;
    let (_, segunda) = registrar_ausencia(&e.app, &e.supervisor.1, dias[0], dias[0], e.enfermedad).await;
    let (_, decidida) = registrar_ausencia(&e.app, &e.colaborador.1, dias[2], dias[2], e.enfermedad).await;
    decidir(&e.app, &e.rrhh.1, id_de(&decidida), "justificada").await;
    let (estado, lista) = listar(&e.app, &e.rrhh.1, "pendientes").await;
    assert_eq!(estado, StatusCode::OK);
    let ids: Vec<u64> = lista.as_array().unwrap().iter().map(id_de).collect();
    assert_eq!(ids, vec![id_de(&primera), id_de(&segunda)]);
    for cookie in [&e.colaborador.1, &e.supervisor.1] {
        let (estado, _) = listar(&e.app, cookie, "pendientes").await;
        assert_eq!(estado, StatusCode::FORBIDDEN);
    }
}

#[sqlx::test]
async fn motivo_del_catalogo_o_texto(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let dia = ultimo_dia_laborable(&pool).await;
    let base = |extra: Value| {
        let mut cuerpo = json!({"tipo": "ausencia", "fecha_inicio": dia});
        cuerpo.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        cuerpo
    };
    let (estado, error) = enviar(&e.app, &e.colaborador.1, base(json!({}))).await;
    assert_eq!((estado, codigo(&error)), (StatusCode::BAD_REQUEST, "motivo_obligatorio"));
    let ambos = base(json!({"motivo_id": e.enfermedad, "motivo_otro": "Otro"}));
    let (estado, error) = enviar(&e.app, &e.colaborador.1, ambos).await;
    assert_eq!((estado, codigo(&error)), (StatusCode::BAD_REQUEST, "motivo_obligatorio"));
    sqlx::query("UPDATE motivos_incidencia SET activo = FALSE WHERE id = ?").bind(e.enfermedad).execute(&pool).await.unwrap();
    let (estado, error) = enviar(&e.app, &e.colaborador.1, base(json!({"motivo_id": e.enfermedad}))).await;
    assert_eq!((estado, codigo(&error)), (StatusCode::BAD_REQUEST, "motivo_invalido"));
    let (estado, error) = enviar(&e.app, &e.colaborador.1, base(json!({"motivo_id": 999_999}))).await;
    assert_eq!((estado, codigo(&error)), (StatusCode::BAD_REQUEST, "motivo_invalido"));
    let largo = "a".repeat(301);
    let (estado, error) = enviar(&e.app, &e.colaborador.1, base(json!({"motivo_otro": largo}))).await;
    assert_eq!((estado, codigo(&error)), (StatusCode::BAD_REQUEST, "motivo_invalido"));
    let (estado, error) = enviar(&e.app, &e.colaborador.1, base(json!({"motivo_otro": "   "}))).await;
    assert_eq!((estado, codigo(&error)), (StatusCode::BAD_REQUEST, "motivo_obligatorio"));
    let (estado, error) = enviar(&e.app, &e.colaborador.1, base(json!({"motivo_otro": "x", "comentario": "c".repeat(301)}))).await;
    assert_eq!((estado, codigo(&error)), (StatusCode::BAD_REQUEST, "comentario_invalido"));
    let texto = "<script>alert(1)</script>";
    let (estado, creada) = enviar(&e.app, &e.colaborador.1, base(json!({"motivo_otro": texto}))).await;
    assert_eq!(estado, StatusCode::CREATED);
    assert_eq!(creada["motivo"], texto);
}

#[sqlx::test]
async fn validaciones_de_fecha_y_departamento(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let hoy = hoy_en_panama();
    let (estado, error) = registrar_ausencia(&e.app, &e.colaborador.1, hoy + Duration::days(1), hoy + Duration::days(1), e.enfermedad).await;
    assert_eq!((estado, codigo(&error)), (StatusCode::BAD_REQUEST, "fecha_futura"));
    let antigua = hoy - Duration::days(61);
    let (estado, error) = registrar_ausencia(&e.app, &e.colaborador.1, antigua, antigua, e.enfermedad).await;
    assert_eq!((estado, codigo(&error)), (StatusCode::BAD_REQUEST, "fecha_muy_antigua"));
    let (estado, error) = registrar_ausencia(&e.app, &e.colaborador.1, hoy - Duration::days(3), hoy - Duration::days(5), e.enfermedad).await;
    assert_eq!((estado, codigo(&error)), (StatusCode::BAD_REQUEST, "rango_invalido"));
    let dia = ultimo_dia_laborable(&pool).await;
    sqlx::query("UPDATE usuarios SET fecha_ingreso = ? WHERE id = ?").bind(hoy).bind(e.colaborador.0).execute(&pool).await.unwrap();
    let (estado, error) = registrar_ausencia(&e.app, &e.colaborador.1, dia, dia, e.enfermedad).await;
    assert_eq!((estado, codigo(&error)), (StatusCode::BAD_REQUEST, "antes_del_ingreso"));
    let (_, cookie_sin_dep) = persona_con_sesion(&pool, &e.app, "sin@empresa.com", Rol::Colaborador, None).await;
    let (estado, error) = registrar_ausencia(&e.app, &cookie_sin_dep, dia, dia, e.enfermedad).await;
    assert_eq!((estado, codigo(&error)), (StatusCode::BAD_REQUEST, "sin_departamento"));
}

#[sqlx::test]
async fn gerencia_y_admin_no_registran(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let dia = ultimo_dia_laborable(&pool).await;
    for (correo, rol) in [("ger@empresa.com", Rol::Gerencia), ("adm@empresa.com", Rol::Admin)] {
        let (_, cookie) = persona_con_sesion(&pool, &e.app, correo, rol, Some(e.dep)).await;
        let (estado, _) = registrar_ausencia(&e.app, &cookie, dia, dia, e.enfermedad).await;
        assert_eq!(estado, StatusCode::FORBIDDEN, "{correo}");
        for cual in ["mias", "departamento", "pendientes"] {
            let (estado, _) = listar(&e.app, &cookie, cual).await;
            assert_eq!(estado, StatusCode::FORBIDDEN, "{correo} {cual}");
        }
    }
}

#[sqlx::test]
async fn sin_sesion_401(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let (estado, _, _) = pedir(&app, "POST", "/api/incidencias", None, Some(json!({}))).await;
    assert_eq!(estado, StatusCode::UNAUTHORIZED);
    for cual in ["mias", "departamento", "pendientes"] {
        let (estado, _, _) = pedir(&app, "GET", &format!("/api/incidencias/{cual}"), None, None).await;
        assert_eq!(estado, StatusCode::UNAUTHORIZED, "{cual}");
    }
    let (estado, _, _) = pedir(&app, "POST", "/api/incidencias/1/decidir", None, Some(json!({"decision": "justificada"}))).await;
    assert_eq!(estado, StatusCode::UNAUTHORIZED);
}

#[sqlx::test]
async fn ausencia_sobre_permiso_por_horas_aprobado_da_409(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let dia = ultimo_dia_laborable(&pool).await;
    insertar_permiso_por_horas_aprobado(&pool, e.colaborador.0, e.dep, dia, "09:00", "10:00").await;
    let (estado, error) = registrar_ausencia(&e.app, &e.colaborador.1, dia, dia, e.enfermedad).await;
    assert_eq!((estado, codigo(&error)), (StatusCode::CONFLICT, "dia_ya_cubierto"));
}

#[sqlx::test]
async fn ausencia_el_segundo_dia_de_un_permiso_por_horas_da_409(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let dias = dias_laborables_anteriores(&pool, 2).await;
    insertar_permiso_por_horas_de_varios_dias(&pool, e.colaborador.0, e.dep, (dias[0], dias[1]), ("09:00", "10:00"), "aprobada").await;
    let (estado, error) = registrar_ausencia(&e.app, &e.colaborador.1, dias[1], dias[1], e.enfermedad).await;
    assert_eq!((estado, codigo(&error)), (StatusCode::CONFLICT, "dia_ya_cubierto"));
}

#[sqlx::test]
async fn tardanza_el_segundo_dia_de_un_permiso_por_horas_descuenta_el_permiso(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let dias = dias_laborables_anteriores(&pool, 2).await;
    insertar_permiso_por_horas_de_varios_dias(&pool, e.colaborador.0, e.dep, (dias[0], dias[1]), ("09:00", "10:00"), "aprobada").await;
    let (estado, creada) = registrar_tardanza(&e.app, &e.colaborador.1, dias[1], "10:30", e.enfermedad).await;
    assert_eq!(estado, StatusCode::CREATED, "{creada}");
    assert_eq!(creada["minutos"], 90);
}

/// Hace que el único horario del departamento rija desde `desde` (para probar fechas anteriores al primer horario).
async fn horario_desde(pool: &MySqlPool, dep: u64, desde: chrono::NaiveDate) {
    sqlx::query("UPDATE horarios_base SET vigente_desde = ? WHERE departamento_id = ?")
        .bind(desde)
        .bind(dep)
        .execute(pool)
        .await
        .expect("mover el horario");
}

#[sqlx::test]
async fn ausencia_anterior_al_primer_horario_usa_el_primero(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let hoy = hoy_en_panama();
    horario_desde(&pool, e.dep, hoy).await;
    let dias = dias_laborables_anteriores(&pool, 3).await;
    let (estado, creada) = registrar_ausencia(&e.app, &e.colaborador.1, dias[0], dias[2], e.enfermedad).await;
    assert_eq!(estado, StatusCode::CREATED, "{creada}");
    let esperados: Vec<String> = dias[0]
        .iter_days()
        .take_while(|dia| *dia <= dias[2])
        .filter(|dia| dias.contains(dia))
        .map(|dia| dia.to_string())
        .collect();
    assert_eq!(creada["dias"], json!(esperados));
}

#[sqlx::test]
async fn tardanza_anterior_al_primer_horario_usa_el_primero(pool: MySqlPool) {
    let e = escenario(&pool).await;
    horario_desde(&pool, e.dep, hoy_en_panama()).await;
    let dia = ultimo_dia_laborable(&pool).await;
    let (estado, creada) = registrar_tardanza(&e.app, &e.colaborador.1, dia, "09:30", e.enfermedad).await;
    assert_eq!(estado, StatusCode::CREATED, "{creada}");
    assert_eq!(creada["minutos"], 90);
}

/// Hora de inicio guardada ("HH:MM:SS") de una tardanza.
async fn hora_inicio_en_base(pool: &MySqlPool, id: u64) -> String {
    let (hora,): (String,) = sqlx::query_as("SELECT CAST(hora_inicio AS CHAR) FROM incidencias WHERE id = ?")
        .bind(id)
        .fetch_one(pool)
        .await
        .expect("hora de inicio");
    hora
}

#[sqlx::test]
async fn tardanza_con_permiso_a_mitad_descuenta_y_guarda_el_inicio(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let dias = dias_laborables_anteriores(&pool, 2).await;
    insertar_permiso_por_horas_aprobado(&pool, e.colaborador.0, e.dep, dias[1], "09:00", "10:00").await;
    let (estado, creada) = registrar_tardanza(&e.app, &e.colaborador.1, dias[1], "10:30", e.enfermedad).await;
    assert_eq!(estado, StatusCode::CREATED, "{creada}");
    assert_eq!(creada["minutos"], 90);
    assert_eq!(hora_inicio_en_base(&pool, id_de(&creada)).await, "08:00:00");

    insertar_permiso_por_horas_aprobado(&pool, e.colaborador.0, e.dep, dias[0], "08:00", "09:00").await;
    let (estado, creada) = registrar_tardanza(&e.app, &e.colaborador.1, dias[0], "09:30", e.enfermedad).await;
    assert_eq!(estado, StatusCode::CREATED, "{creada}");
    assert_eq!(creada["minutos"], 30);
    assert_eq!(hora_inicio_en_base(&pool, id_de(&creada)).await, "09:00:00");
}
