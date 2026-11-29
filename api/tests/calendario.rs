//! Pruebas del calendario: alcance por rol, privacidad del motivo, fechas de cada evento y día lleno.
//! Patrón: pruebas de integración contra MariaDB real (`#[sqlx::test]`) llamando al router sin red.
//! Semana de prueba: lunes 2027-03-01 a domingo 2027-03-07 (sin feriados, siempre en el futuro).

mod comun;

use axum::http::StatusCode;
use gestio_api::roles::Rol;
use serde_json::{json, Value};
use sqlx::MySqlPool;

use comun::solicitudes::{
    aprobar_por_api, departamento, pedir_permiso_de_dia, pedir_permiso_por_horas, pedir_vacaciones, persona_con_sesion,
    tipo_permiso,
};
use comun::{app_de_prueba, pedir};

/// Una empresa de prueba: Ventas (con supervisor, Ana y Beto) y Soporte (sin supervisor, Carla), RRHH, Gerencia y Admin.
struct Empresa {
    app: axum::Router,
    ventas: u64,
    soporte: u64,
    cookie_supervisor: String,
    ana_id: u64,
    cookie_ana: String,
    beto_id: u64,
    cookie_beto: String,
    carla_id: u64,
    cookie_carla: String,
    cookie_rrhh: String,
    cookie_gerencia: String,
    cookie_admin: String,
}

impl Empresa {
    /// Arma las dos áreas y a todas las personas, con sesión iniciada.
    async fn armar(pool: &MySqlPool, limite_por_dia: u32) -> Self {
        let app = app_de_prueba(pool.clone()).await;
        let (supervisor_id, cookie_supervisor) = persona_con_sesion(pool, &app, "sup@empresa.com", Rol::Supervisor, None).await;
        let ventas = departamento(pool, "Ventas", Some(supervisor_id), limite_por_dia, 5).await;
        sqlx::query("UPDATE usuarios SET departamento_id = ? WHERE id = ?")
            .bind(ventas)
            .bind(supervisor_id)
            .execute(pool)
            .await
            .unwrap();
        let soporte = departamento(pool, "Soporte", None, limite_por_dia, 5).await;
        let (ana_id, cookie_ana) = persona_con_sesion(pool, &app, "ana@empresa.com", Rol::Colaborador, Some(ventas)).await;
        let (beto_id, cookie_beto) = persona_con_sesion(pool, &app, "beto@empresa.com", Rol::Colaborador, Some(ventas)).await;
        let (carla_id, cookie_carla) = persona_con_sesion(pool, &app, "carla@empresa.com", Rol::Colaborador, Some(soporte)).await;
        let (_, cookie_rrhh) = persona_con_sesion(pool, &app, "rrhh@empresa.com", Rol::Rrhh, None).await;
        let (_, cookie_gerencia) = persona_con_sesion(pool, &app, "gerencia@empresa.com", Rol::Gerencia, None).await;
        let (_, cookie_admin) = persona_con_sesion(pool, &app, "admin@empresa.com", Rol::Admin, None).await;
        Self {
            app,
            ventas,
            soporte,
            cookie_supervisor,
            ana_id,
            cookie_ana,
            beto_id,
            cookie_beto,
            carla_id,
            cookie_carla,
            cookie_rrhh,
            cookie_gerencia,
            cookie_admin,
        }
    }

    /// Lleva una solicitud (creada por la API) hasta aprobada, con el supervisor de Ventas y RRHH.
    async fn aprobar(&self, pool: &MySqlPool, solicitud: &Value) {
        aprobar_por_api(pool, &self.app, id_de(solicitud), &self.cookie_supervisor, &self.cookie_rrhh).await;
    }

    /// Consulta el calendario con la cadena de consulta dada.
    async fn ver(&self, cookie: &str, consulta: &str) -> (StatusCode, Value) {
        let (estado, _, json) = pedir(&self.app, "GET", &format!("/api/calendario?{consulta}"), Some(cookie), None).await;
        (estado, json)
    }

    /// Consulta la semana de prueba y exige que responda 200.
    async fn ver_semana(&self, cookie: &str) -> Value {
        let (estado, json) = self.ver(cookie, "desde=2027-03-01&hasta=2027-03-07").await;
        assert_eq!(estado, StatusCode::OK, "{json}");
        json
    }
}

/// Id de una solicitud devuelta por la API.
fn id_de(solicitud: &Value) -> u64 {
    solicitud["id"].as_u64().expect("id de solicitud")
}

/// Ids de las personas de los eventos, en el orden recibido.
fn personas(respuesta: &Value) -> Vec<u64> {
    respuesta["eventos"].as_array().expect("eventos").iter().map(|evento| evento["persona"]["id"].as_u64().unwrap()).collect()
}

/// Inserta un feriado (o lo actualiza si esa fecha ya existe).
async fn poner_feriado(pool: &MySqlPool, fecha: &str, nombre: &str, activo: bool) {
    sqlx::query(
        "INSERT INTO feriados (fecha, nombre, activo, precargado, creado_en, actualizado_en) \
         VALUES (?, ?, ?, FALSE, UTC_TIMESTAMP(3), UTC_TIMESTAMP(3)) \
         ON DUPLICATE KEY UPDATE nombre = VALUES(nombre), activo = VALUES(activo)",
    )
    .bind(fecha)
    .bind(nombre)
    .bind(activo)
    .execute(pool)
    .await
    .unwrap();
}

#[sqlx::test]
async fn colaborador_ve_solo_su_departamento(pool: MySqlPool) {
    let empresa = Empresa::armar(&pool, 5).await;
    let (_, vacaciones) = pedir_vacaciones(&empresa.app, &empresa.cookie_ana, "2027-03-02", "2027-03-03").await;
    empresa.aprobar(&pool, &vacaciones).await;
    let (_, ajena) = pedir_vacaciones(&empresa.app, &empresa.cookie_carla, "2027-03-04", "2027-03-05").await;
    empresa.aprobar(&pool, &ajena).await;

    let json = empresa.ver_semana(&empresa.cookie_beto).await;
    assert_eq!(personas(&json), vec![empresa.ana_id]);
    assert_eq!(json["departamento"], json!({"id": empresa.ventas, "nombre": "Ventas"}));
    assert_eq!(json["dias"].as_array().unwrap().len(), 7);
    assert_eq!(json["feriados"], json!([]));
    let evento = &json["eventos"][0];
    assert_eq!(evento["tipo"], "vacaciones");
    assert_eq!(evento["fechas"], json!(["2027-03-02", "2027-03-03"]));
    assert_eq!(evento["departamento"], json!({"id": empresa.ventas, "nombre": "Ventas"}));
    assert_eq!(evento["es_mio"], false);
    assert!(evento["hora_inicio"].is_null() && evento["tipo_permiso"].is_null());

    let json = empresa.ver_semana(&empresa.cookie_ana).await;
    assert_eq!(json["eventos"][0]["es_mio"], true);
    let json = empresa.ver_semana(&empresa.cookie_carla).await;
    assert_eq!(personas(&json), vec![empresa.carla_id]);
}

#[sqlx::test]
async fn pedir_otro_departamento_da_403(pool: MySqlPool) {
    let empresa = Empresa::armar(&pool, 5).await;
    let otro = format!("desde=2027-03-01&hasta=2027-03-07&departamento_id={}", empresa.soporte);
    for cookie in [&empresa.cookie_beto, &empresa.cookie_supervisor] {
        let (estado, json) = empresa.ver(cookie, &otro).await;
        assert_eq!((estado, json["error"].as_str()), (StatusCode::FORBIDDEN, Some("prohibido")));
        assert!(json.get("eventos").is_none());
        let propio = format!("desde=2027-03-01&hasta=2027-03-07&departamento_id={}", empresa.ventas);
        let (estado, _) = empresa.ver(cookie, &propio).await;
        assert_eq!(estado, StatusCode::OK);
    }
}

#[sqlx::test]
async fn rrhh_y_gerencia_ven_todo_y_filtran(pool: MySqlPool) {
    let empresa = Empresa::armar(&pool, 5).await;
    let (_, de_ana) = pedir_vacaciones(&empresa.app, &empresa.cookie_ana, "2027-03-02", "2027-03-03").await;
    empresa.aprobar(&pool, &de_ana).await;
    let (_, de_carla) = pedir_vacaciones(&empresa.app, &empresa.cookie_carla, "2027-03-04", "2027-03-05").await;
    empresa.aprobar(&pool, &de_carla).await;

    for cookie in [&empresa.cookie_rrhh, &empresa.cookie_gerencia] {
        let json = empresa.ver_semana(cookie).await;
        assert_eq!(personas(&json), vec![empresa.ana_id, empresa.carla_id]);
        assert!(json["departamento"].is_null());
        assert_eq!(json["dias"], json!([]));

        let consulta = format!("desde=2027-03-01&hasta=2027-03-07&departamento_id={}", empresa.soporte);
        let (estado, json) = empresa.ver(cookie, &consulta).await;
        assert_eq!(estado, StatusCode::OK);
        assert_eq!(personas(&json), vec![empresa.carla_id]);
        assert_eq!(json["departamento"], json!({"id": empresa.soporte, "nombre": "Soporte"}));
        assert_eq!(json["dias"].as_array().unwrap().len(), 7);

        let (estado, json) = empresa.ver(cookie, "desde=2027-03-01&hasta=2027-03-07&departamento_id=999999").await;
        assert_eq!((estado, json["error"].as_str()), (StatusCode::NOT_FOUND, Some("no_encontrado")));
    }
}

#[sqlx::test]
async fn admin_no_tiene_calendario(pool: MySqlPool) {
    let empresa = Empresa::armar(&pool, 5).await;
    let (estado, json) = empresa.ver(&empresa.cookie_admin, "desde=2027-03-01&hasta=2027-03-07").await;
    assert_eq!((estado, json["error"].as_str()), (StatusCode::FORBIDDEN, Some("prohibido")));
}

#[sqlx::test]
async fn sin_sesion_da_401(pool: MySqlPool) {
    let app = app_de_prueba(pool).await;
    let (estado, _, _) = pedir(&app, "GET", "/api/calendario?desde=2027-03-01&hasta=2027-03-07", None, None).await;
    assert_eq!(estado, StatusCode::UNAUTHORIZED);
}

#[sqlx::test]
async fn solo_aparecen_las_aprobadas(pool: MySqlPool) {
    let empresa = Empresa::armar(&pool, 5).await;
    let cita = tipo_permiso(&pool, "Cita médica").await;
    let dias = ["2027-03-01", "2027-03-02", "2027-03-03", "2027-03-04", "2027-03-05"];
    let mut ids = Vec::new();
    for dia in dias {
        let (estado, solicitud) = pedir_permiso_de_dia(&empresa.app, &empresa.cookie_ana, cita, dia).await;
        assert_eq!(estado, StatusCode::CREATED);
        ids.push(id_de(&solicitud));
    }
    // ids[0] queda pendiente; las siguientes pasan a otros estados que no son "aprobada"; ids[4] se aprueba.
    for (id, estado) in [(ids[1], "rechazada"), (ids[2], "devuelta"), (ids[3], "cancelada")] {
        sqlx::query("UPDATE solicitudes SET estado = ? WHERE id = ?").bind(estado).bind(id).execute(&pool).await.unwrap();
    }
    empresa.aprobar(&pool, &json!({"id": ids[4]})).await;

    for cookie in [&empresa.cookie_beto, &empresa.cookie_rrhh] {
        let json = empresa.ver_semana(cookie).await;
        assert_eq!(json["eventos"].as_array().unwrap().len(), 1);
        assert_eq!(json["eventos"][0]["fechas"], json!(["2027-03-05"]));
    }
}

#[sqlx::test]
async fn el_motivo_del_permiso_es_privado(pool: MySqlPool) {
    let empresa = Empresa::armar(&pool, 5).await;
    let incapacidad = tipo_permiso(&pool, "Incapacidad CSS").await;
    let cuerpo = json!({
        "tipo": "permiso_dia", "tipo_permiso_id": incapacidad, "fecha_inicio": "2027-03-02", "comentario": "comentario-secreto"
    });
    let (estado, _, creada) = pedir(&empresa.app, "POST", "/api/solicitudes", Some(&empresa.cookie_beto), Some(cuerpo)).await;
    assert_eq!(estado, StatusCode::CREATED);
    empresa.aprobar(&pool, &creada).await;

    // Quien no debe verlo: la compañera y Gerencia. Ni el texto del motivo, ni el comentario, ni el goce de sueldo.
    for cookie in [&empresa.cookie_ana, &empresa.cookie_gerencia] {
        let json = empresa.ver_semana(cookie).await;
        assert_eq!(personas(&json), vec![empresa.beto_id]);
        assert!(json["eventos"][0]["tipo_permiso"].is_null());
        let texto = json.to_string();
        assert!(!texto.contains("Incapacidad CSS") && !texto.contains("comentario-secreto"), "{texto}");
        assert!(!texto.contains("con_goce") && !texto.contains("\"comentario\""), "{texto}");
    }
    // Quien sí: la propia persona, su supervisor y RRHH (y aun así, sin el comentario).
    for cookie in [&empresa.cookie_beto, &empresa.cookie_supervisor, &empresa.cookie_rrhh] {
        let json = empresa.ver_semana(cookie).await;
        assert_eq!(json["eventos"][0]["tipo_permiso"]["nombre"], "Incapacidad CSS");
        assert!(!json.to_string().contains("comentario-secreto"));
    }
}

#[sqlx::test]
async fn vacaciones_que_cruzan_la_ventana_y_el_anio(pool: MySqlPool) {
    let empresa = Empresa::armar(&pool, 5).await;
    let (estado, vacaciones) = pedir_vacaciones(&empresa.app, &empresa.cookie_ana, "2026-12-28", "2027-01-05").await;
    assert_eq!(estado, StatusCode::CREATED, "{vacaciones}");
    empresa.aprobar(&pool, &vacaciones).await;

    let (estado, json) = empresa.ver(&empresa.cookie_beto, "desde=2026-12-27&hasta=2027-01-02").await;
    assert_eq!(estado, StatusCode::OK);
    let fechas = json["eventos"][0]["fechas"].as_array().unwrap();
    assert_eq!(fechas.len(), 6);
    assert_eq!(fechas[0], "2026-12-28");
    assert_eq!(fechas[5], "2027-01-02");
}

#[sqlx::test]
async fn permiso_por_horas_trae_horario(pool: MySqlPool) {
    let empresa = Empresa::armar(&pool, 5).await;
    let cita = tipo_permiso(&pool, "Cita médica").await;
    let (estado, permiso) = pedir_permiso_por_horas(&empresa.app, &empresa.cookie_ana, cita, "2027-03-02", "09:00", "11:00").await;
    assert_eq!(estado, StatusCode::CREATED);
    empresa.aprobar(&pool, &permiso).await;

    let json = empresa.ver_semana(&empresa.cookie_beto).await;
    let evento = &json["eventos"][0];
    assert_eq!(evento["tipo"], "permiso_horas");
    assert_eq!(evento["fechas"], json!(["2027-03-02"]));
    assert_eq!((evento["hora_inicio"].as_str(), evento["hora_fin"].as_str()), (Some("09:00"), Some("11:00")));
}

#[sqlx::test]
async fn quien_cambia_de_departamento_conserva_lo_suyo(pool: MySqlPool) {
    let empresa = Empresa::armar(&pool, 5).await;
    let (_, vacaciones) = pedir_vacaciones(&empresa.app, &empresa.cookie_ana, "2027-03-02", "2027-03-03").await;
    empresa.aprobar(&pool, &vacaciones).await;
    sqlx::query("UPDATE usuarios SET departamento_id = ? WHERE id = ?")
        .bind(empresa.soporte)
        .bind(empresa.ana_id)
        .execute(&pool)
        .await
        .unwrap();

    // Ana, ya en Soporte, sigue viendo sus vacaciones (el cupo quedó en Ventas).
    let json = empresa.ver_semana(&empresa.cookie_ana).await;
    assert_eq!(json["departamento"]["id"], empresa.soporte);
    assert_eq!(personas(&json), vec![empresa.ana_id]);
    assert_eq!(json["eventos"][0]["es_mio"], true);
    assert_eq!(json["eventos"][0]["departamento"]["id"], empresa.ventas);
    // Ventas también las ve, porque ahí se cuenta el cupo; Soporte (Carla) no.
    assert_eq!(personas(&empresa.ver_semana(&empresa.cookie_beto).await), vec![empresa.ana_id]);
    assert!(personas(&empresa.ver_semana(&empresa.cookie_carla).await).is_empty());
}

#[sqlx::test]
async fn inactivos_y_admin_no_aparecen(pool: MySqlPool) {
    let empresa = Empresa::armar(&pool, 5).await;
    for cookie in [&empresa.cookie_ana, &empresa.cookie_beto, &empresa.cookie_carla] {
        let (_, vacaciones) = pedir_vacaciones(&empresa.app, cookie, "2027-03-02", "2027-03-03").await;
        empresa.aprobar(&pool, &vacaciones).await;
    }
    assert_eq!(personas(&empresa.ver_semana(&empresa.cookie_rrhh).await).len(), 3);

    sqlx::query("UPDATE usuarios SET activo = FALSE WHERE id = ?").bind(empresa.beto_id).execute(&pool).await.unwrap();
    sqlx::query("UPDATE usuarios SET rol = 'admin' WHERE id = ?").bind(empresa.carla_id).execute(&pool).await.unwrap();
    assert_eq!(personas(&empresa.ver_semana(&empresa.cookie_rrhh).await), vec![empresa.ana_id]);
}

#[sqlx::test]
async fn dia_lleno_igual_que_disponibilidad(pool: MySqlPool) {
    let empresa = Empresa::armar(&pool, 1).await;
    let tramite = tipo_permiso(&pool, "Trámite personal").await;
    let (_, permiso) = pedir_permiso_de_dia(&empresa.app, &empresa.cookie_ana, tramite, "2027-03-03").await;
    empresa.aprobar(&pool, &permiso).await;

    let calendario = empresa.ver_semana(&empresa.cookie_beto).await;
    let consulta = "/api/solicitudes/disponibilidad?desde=2027-03-01&hasta=2027-03-07";
    let (_, _, disponibilidad) = pedir(&empresa.app, "GET", consulta, Some(&empresa.cookie_beto), None).await;
    let dias = calendario["dias"].as_array().unwrap();
    assert_eq!(dias.len(), 7);
    for (dia, esperado) in dias.iter().zip(disponibilidad["dias"].as_array().unwrap()) {
        assert_eq!(dia["fecha"], esperado["fecha"]);
        assert_eq!(dia["laborable"], esperado["laborable"]);
        assert_eq!(dia["lleno"], esperado["lleno"]);
    }
    assert_eq!(dias[2]["lleno"], true);
    assert_eq!(dias[0]["lleno"], false);
    assert_eq!(dias[5]["laborable"], false);
}

#[sqlx::test]
async fn rango_invalido(pool: MySqlPool) {
    let empresa = Empresa::armar(&pool, 5).await;
    for consulta in ["desde=2027-03-07&hasta=2027-03-01", "desde=2027-03-01&hasta=2027-05-02"] {
        let (estado, json) = empresa.ver(&empresa.cookie_beto, consulta).await;
        assert_eq!((estado, json["error"].as_str()), (StatusCode::BAD_REQUEST, Some("rango_invalido")), "{consulta}");
    }
    let (estado, json) = empresa.ver(&empresa.cookie_beto, "desde=2027-03-01&hasta=2027-05-01").await;
    assert_eq!(estado, StatusCode::OK);
    assert_eq!(json["dias"].as_array().unwrap().len(), 62);
}

#[sqlx::test]
async fn feriado_inactivo_no_aparece(pool: MySqlPool) {
    let empresa = Empresa::armar(&pool, 5).await;
    poner_feriado(&pool, "2027-03-03", "Feriado activo", true).await;
    poner_feriado(&pool, "2027-03-04", "Feriado inactivo", false).await;
    let json = empresa.ver_semana(&empresa.cookie_beto).await;
    assert_eq!(json["feriados"], json!([{"fecha": "2027-03-03", "nombre": "Feriado activo"}]));
}

#[sqlx::test]
async fn lo_propio_aparece_aunque_se_filtre_otro_departamento(pool: MySqlPool) {
    let empresa = Empresa::armar(&pool, 5).await;
    let (_, de_ana) = pedir_vacaciones(&empresa.app, &empresa.cookie_ana, "2027-03-02", "2027-03-03").await;
    empresa.aprobar(&pool, &de_ana).await;
    // Otra persona de RRHH, asignada a Soporte, con vacaciones propias (se aprueban solas), mira Ventas.
    let (rrhh_id, cookie_rrhh) = persona_con_sesion(&pool, &empresa.app, "rrhh2@empresa.com", Rol::Rrhh, Some(empresa.soporte)).await;
    let (estado, propias) = pedir_vacaciones(&empresa.app, &cookie_rrhh, "2027-03-04", "2027-03-05").await;
    assert_eq!(estado, StatusCode::CREATED);
    empresa.aprobar(&pool, &propias).await;

    let consulta = format!("desde=2027-03-01&hasta=2027-03-07&departamento_id={}", empresa.ventas);
    let (estado, json) = empresa.ver(&cookie_rrhh, &consulta).await;
    assert_eq!(estado, StatusCode::OK);
    assert_eq!(personas(&json), vec![empresa.ana_id, rrhh_id]);
    assert_eq!(json["eventos"][1]["es_mio"], true);
    assert_eq!(json["eventos"][1]["departamento"]["id"], empresa.soporte);
}

#[sqlx::test]
async fn evento_sin_dias_visibles_no_se_envia(pool: MySqlPool) {
    let empresa = Empresa::armar(&pool, 5).await;
    let cita = tipo_permiso(&pool, "Cita médica").await;
    let (_, permiso) = pedir_permiso_de_dia(&empresa.app, &empresa.cookie_ana, cita, "2027-03-04").await;
    empresa.aprobar(&pool, &permiso).await;
    // Se imita un permiso aprobado sin ningún día de cupo en la ventana quitándole sus unidades de cupo.
    sqlx::query("DELETE FROM cupos_solicitud WHERE solicitud_id = ?").bind(id_de(&permiso)).execute(&pool).await.unwrap();

    // Ni la propia persona ni una compañera reciben un evento con `fechas` vacías.
    for cookie in [&empresa.cookie_ana, &empresa.cookie_beto] {
        let json = empresa.ver_semana(cookie).await;
        assert_eq!(json["eventos"], json!([]));
    }
}

#[sqlx::test]
async fn otro_supervisor_del_departamento_no_ve_el_motivo(pool: MySqlPool) {
    let empresa = Empresa::armar(&pool, 5).await;
    // Segunda persona con rol supervisor en Ventas, pero no es la asignada como supervisor del departamento.
    let (_, cookie_otro) = persona_con_sesion(&pool, &empresa.app, "sup2@empresa.com", Rol::Supervisor, Some(empresa.ventas)).await;
    let incapacidad = tipo_permiso(&pool, "Incapacidad CSS").await;
    let (_, de_beto) = pedir_permiso_de_dia(&empresa.app, &empresa.cookie_beto, incapacidad, "2027-03-02").await;
    empresa.aprobar(&pool, &de_beto).await;
    let (estado, del_titular) = pedir_permiso_de_dia(&empresa.app, &empresa.cookie_supervisor, incapacidad, "2027-03-03").await;
    assert_eq!(estado, StatusCode::CREATED);
    empresa.aprobar(&pool, &del_titular).await;

    let json = empresa.ver_semana(&cookie_otro).await;
    assert_eq!(json["eventos"].as_array().unwrap().len(), 2);
    assert!(json["eventos"].as_array().unwrap().iter().all(|evento| evento["tipo_permiso"].is_null()));
    assert!(!json.to_string().contains("Incapacidad CSS"));

    let json = empresa.ver_semana(&empresa.cookie_supervisor).await;
    let eventos = json["eventos"].as_array().unwrap();
    assert!(eventos.iter().all(|evento| evento["tipo_permiso"]["nombre"] == "Incapacidad CSS"));
}
