//! Pruebas del panel de Gerencia: roles, "fuera hoy", ranking del período, horas extra de quincenas cerradas, saldos,
//! solicitudes pendientes, filtro por departamento y errores. Registros decididos insertados directo (fechas fijas de
//! octubre de 2026 para el período; "hoy" es el de Panamá).
//! Patrón: pruebas de integración contra MariaDB real (`#[sqlx::test]`) llamando al router sin red.

mod comun;

use axum::http::StatusCode;
use chrono::{Datelike, Duration, NaiveDate};
use gestio_api::fechas::hoy_en_panama;
use gestio_api::roles::Rol;
use serde_json::{json, Value};
use sqlx::MySqlPool;

use comun::planilla::{insertar_ausencia_con_estado, insertar_tardanza, octubre};
use comun::registros::{insertar_solicitud_de_dias, motivo};
use comun::solicitudes::{departamento, persona_con_sesion};
use comun::{app_de_prueba, pedir};

/// Empresa de prueba: Ventas y Soporte, con RRHH y Gerencia con sesión.
struct Empresa {
    app: axum::Router,
    ventas: u64,
    soporte: u64,
    rrhh_id: u64,
    cookie_rrhh: String,
    cookie_gerencia: String,
}

impl Empresa {
    /// Arma los departamentos y a RRHH y Gerencia.
    async fn armar(pool: &MySqlPool) -> Self {
        let app = app_de_prueba(pool.clone()).await;
        let ventas = departamento(pool, "Ventas", None, 5, 5).await;
        let soporte = departamento(pool, "Soporte", None, 5, 5).await;
        let (rrhh_id, cookie_rrhh) = persona_con_sesion(pool, &app, "rrhh@empresa.com", Rol::Rrhh, None).await;
        let (_, cookie_gerencia) = persona_con_sesion(pool, &app, "gerencia@empresa.com", Rol::Gerencia, None).await;
        Self { app, ventas, soporte, rrhh_id, cookie_rrhh, cookie_gerencia }
    }

    /// Pide el panel como Gerencia con la consulta dada (por ejemplo `?anio=2026&mes=10`).
    async fn panel(&self, consulta: &str) -> (StatusCode, Value) {
        let ruta = format!("/api/gerencia/panel{consulta}");
        let (estado, _, cuerpo) = pedir(&self.app, "GET", &ruta, Some(&self.cookie_gerencia), None).await;
        (estado, cuerpo)
    }
}

/// Crea una persona con nombre propio y apellido "Prueba" (así los nombres completos no se repiten) y devuelve su id.
async fn persona(pool: &MySqlPool, app: &axum::Router, nombre: &str, rol: Rol, departamento_id: Option<u64>) -> u64 {
    let correo = format!("{}@empresa.com", nombre.to_lowercase());
    let (id, _) = persona_con_sesion(pool, app, &correo, rol, departamento_id).await;
    sqlx::query("UPDATE usuarios SET nombre = ?, apellido = 'Prueba' WHERE id = ?")
        .bind(nombre)
        .bind(id)
        .execute(pool)
        .await
        .expect("nombrar persona");
    id
}

/// Nombres completos de una lista de personas del JSON.
fn nombres(lista: &Value) -> Vec<String> {
    lista.as_array().expect("lista").iter().map(|persona| persona["nombre_completo"].as_str().expect("nombre").to_string()).collect()
}

/// Pares (nombre completo, disponibles) de una lista de saldos del JSON.
fn saldos(lista: &Value) -> Vec<(String, String)> {
    lista
        .as_array()
        .expect("lista")
        .iter()
        .map(|fila| (fila["persona"]["nombre_completo"].as_str().unwrap().to_string(), fila["disponibles"].as_str().unwrap().to_string()))
        .collect()
}

/// Línea del ranking de la persona, o `None` si no aparece.
fn linea_de<'a>(panel: &'a Value, nombre_completo: &str) -> Option<&'a Value> {
    panel["ranking"].as_array().expect("ranking").iter().find(|linea| linea["persona"]["nombre_completo"] == nombre_completo)
}

/// Permiso por horas del estado dado con sus franjas de 30 minutos (`HH:MM`); devuelve el id de la solicitud.
async fn insertar_permiso_por_horas(
    pool: &MySqlPool,
    persona_id: u64,
    departamento_id: u64,
    estado: &str,
    dia: NaiveDate,
    franjas: &[&str],
) -> u64 {
    let (tipo_permiso,): (u64,) = sqlx::query_as("SELECT id FROM tipos_permiso WHERE nombre = 'Cita médica'")
        .fetch_one(pool)
        .await
        .expect("tipo de permiso");
    let id = sqlx::query(
        "INSERT INTO solicitudes (solicitante_id, departamento_id, tipo, tipo_permiso_id, fecha_inicio, fecha_fin, \
         hora_inicio, hora_fin, estado, con_goce, enviada_en, creado_en, actualizado_en) \
         VALUES (?, ?, 'permiso_horas', ?, ?, ?, '09:00', '10:30', ?, TRUE, UTC_TIMESTAMP(3), UTC_TIMESTAMP(3), UTC_TIMESTAMP(3))",
    )
    .bind(persona_id)
    .bind(departamento_id)
    .bind(tipo_permiso)
    .bind(dia)
    .bind(dia)
    .bind(estado)
    .execute(pool)
    .await
    .expect("insertar permiso por horas")
    .last_insert_id();
    for franja in franjas {
        sqlx::query("INSERT INTO cupos_solicitud (solicitud_id, fecha, franja_inicio) VALUES (?, ?, ?)")
            .bind(id)
            .bind(dia)
            .bind(franja)
            .execute(pool)
            .await
            .expect("insertar franja");
    }
    id
}

/// Ausencia de varios días seguidos ya decidida (una incidencia con un día por fila).
async fn insertar_ausencia_larga(
    pool: &MySqlPool,
    persona_id: u64,
    departamento_id: u64,
    inicio: NaiveDate,
    fin: NaiveDate,
    estado: &str,
) {
    let id = insertar_ausencia_con_estado(pool, persona_id, departamento_id, inicio, estado).await;
    sqlx::query("UPDATE incidencias SET fecha_fin = ? WHERE id = ?").bind(fin).bind(id).execute(pool).await.expect("fin");
    let mut dia = inicio + Duration::days(1);
    while dia <= fin {
        sqlx::query("INSERT INTO dias_incidencia (incidencia_id, persona_id, fecha) VALUES (?, ?, ?)")
            .bind(id)
            .bind(persona_id)
            .bind(dia)
            .execute(pool)
            .await
            .expect("día de la ausencia");
        dia += Duration::days(1);
    }
}

/// Solicitud de vacaciones en el estado dado enviada hace `horas` horas; devuelve su id.
async fn insertar_pendiente(pool: &MySqlPool, persona_id: u64, departamento_id: u64, estado: &str, horas: i64) -> u64 {
    sqlx::query(
        "INSERT INTO solicitudes (solicitante_id, departamento_id, tipo, fecha_inicio, fecha_fin, estado, enviada_en, \
         creado_en, actualizado_en) VALUES (?, ?, 'vacaciones', '2027-03-01', '2027-03-02', ?, \
         DATE_SUB(UTC_TIMESTAMP(3), INTERVAL ? HOUR), UTC_TIMESTAMP(3), UTC_TIMESTAMP(3))",
    )
    .bind(persona_id)
    .bind(departamento_id)
    .bind(estado)
    .bind(horas)
    .execute(pool)
    .await
    .expect("insertar solicitud")
    .last_insert_id()
}

/// Ajuste de saldo en días (las personas de prueba no tienen fecha de ingreso, así que el saldo es solo el ajuste).
async fn ajustar_saldo(pool: &MySqlPool, persona_id: u64, registrado_por: u64, dias: &str) {
    sqlx::query(
        "INSERT INTO ajustes_saldo (usuario_id, dias, motivo, registrado_por, creado_en) VALUES (?, ?, 'Prueba', ?, UTC_TIMESTAMP(3))",
    )
    .bind(persona_id)
    .bind(dias)
    .bind(registrado_por)
    .execute(pool)
    .await
    .expect("ajustar saldo");
}

/// Planilla de quincena que empieza en `inicio` con el estado dado; devuelve su id.
async fn insertar_planilla(pool: &MySqlPool, generada_por: u64, inicio: NaiveDate, estado: &str) -> u64 {
    sqlx::query(
        "INSERT INTO planillas (tipo, anio, mes, mitad, inicio, fin, estado, generada_por, generada_en, recalculada_en) \
         VALUES ('quincena', ?, ?, 'primera', ?, ?, ?, ?, UTC_TIMESTAMP(3), UTC_TIMESTAMP(3))",
    )
    .bind(inicio.year())
    .bind(inicio.month())
    .bind(inicio)
    .bind(inicio + Duration::days(14))
    .bind(estado)
    .bind(generada_por)
    .execute(pool)
    .await
    .expect("insertar planilla")
    .last_insert_id()
}

/// Recibo de una persona con el texto de departamento copiado; devuelve su id.
async fn insertar_recibo(pool: &MySqlPool, planilla_id: u64, persona_id: u64, departamento: Option<&str>) -> u64 {
    sqlx::query(
        "INSERT INTO recibos (planilla_id, persona_id, nombre_completo, cedula, departamento, dias_pagables, total_ingresos, \
         total_descuentos, base_gravable, css, seguro_educativo, isr, neto, advertencias) \
         VALUES (?, ?, 'Prueba', ?, ?, 11, 0, 0, 0, 0, 0, 0, 0, '[]')",
    )
    .bind(planilla_id)
    .bind(persona_id)
    .bind(format!("CED-{persona_id}"))
    .bind(departamento)
    .execute(pool)
    .await
    .expect("insertar recibo")
    .last_insert_id()
}

/// Línea de ingreso del recibo con sus orígenes `(tipo_registro, registro_id)`.
async fn insertar_linea(pool: &MySqlPool, recibo_id: u64, clase: &str, cantidad: Option<&str>, monto: &str, origenes: &[(&str, u64)]) {
    let linea_id = sqlx::query(
        "INSERT INTO lineas_recibo (recibo_id, orden, clase, tipo, concepto, cantidad, monto) VALUES (?, 1, ?, 'ingreso', 'Prueba', ?, ?)",
    )
    .bind(recibo_id)
    .bind(clase)
    .bind(cantidad)
    .bind(monto)
    .execute(pool)
    .await
    .expect("insertar línea")
    .last_insert_id();
    for (tipo, registro_id) in origenes {
        sqlx::query(
            "INSERT INTO origenes_linea (linea_id, tipo_registro, registro_id, fecha, con_efecto) VALUES (?, ?, ?, '2026-10-05', TRUE)",
        )
        .bind(linea_id)
        .bind(tipo)
        .bind(registro_id)
        .execute(pool)
        .await
        .expect("insertar origen");
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn solo_gerencia_y_rrhh(pool: MySqlPool) {
    let empresa = Empresa::armar(&pool).await;
    let (_, cookie_colaborador) =
        persona_con_sesion(&pool, &empresa.app, "col@empresa.com", Rol::Colaborador, Some(empresa.ventas)).await;
    let (_, cookie_supervisor) =
        persona_con_sesion(&pool, &empresa.app, "sup@empresa.com", Rol::Supervisor, Some(empresa.ventas)).await;
    let (_, cookie_admin) = persona_con_sesion(&pool, &empresa.app, "admin@empresa.com", Rol::Admin, None).await;
    for cookie in [&cookie_colaborador, &cookie_supervisor, &cookie_admin] {
        let (estado, _, cuerpo) = pedir(&empresa.app, "GET", "/api/gerencia/panel", Some(cookie), None).await;
        assert_eq!(estado, StatusCode::FORBIDDEN);
        assert_eq!(cuerpo["error"], "prohibido");
    }
    let (estado, _, _) = pedir(&empresa.app, "GET", "/api/gerencia/panel", None, None).await;
    assert_eq!(estado, StatusCode::UNAUTHORIZED);
    let (estado, _, _) = pedir(&empresa.app, "GET", "/api/gerencia/panel", Some(&empresa.cookie_rrhh), None).await;
    assert_eq!(estado, StatusCode::OK);
    let (estado, _) = empresa.panel("").await;
    assert_eq!(estado, StatusCode::OK);
}

#[sqlx::test(migrations = "./migrations")]
async fn fuera_hoy_por_departamento(pool: MySqlPool) {
    let empresa = Empresa::armar(&pool).await;
    let hoy = hoy_en_panama();
    let ana = persona(&pool, &empresa.app, "Ana", Rol::Colaborador, Some(empresa.ventas)).await;
    let beto = persona(&pool, &empresa.app, "Beto", Rol::Colaborador, Some(empresa.ventas)).await;
    let carla = persona(&pool, &empresa.app, "Carla", Rol::Colaborador, Some(empresa.soporte)).await;
    let dani = persona(&pool, &empresa.app, "Dani", Rol::Colaborador, Some(empresa.ventas)).await;
    let eva = persona(&pool, &empresa.app, "Eva", Rol::Colaborador, Some(empresa.ventas)).await;
    let fabi = persona(&pool, &empresa.app, "Fabi", Rol::Colaborador, Some(empresa.ventas)).await;
    let vacio = departamento(&pool, "Archivo", None, 5, 5).await;
    persona(&pool, &empresa.app, "Gabi", Rol::Colaborador, Some(vacio)).await;

    insertar_solicitud_de_dias(&pool, ana, empresa.ventas, "vacaciones", "aprobada", &[hoy - Duration::days(1), hoy]).await;
    insertar_solicitud_de_dias(&pool, beto, empresa.ventas, "permiso_dia", "aprobada", &[hoy]).await;
    // Beto también tiene un permiso por horas hoy: debe salir una sola vez en "permisos".
    insertar_permiso_por_horas(&pool, beto, empresa.ventas, "aprobada", hoy, &["09:00", "09:30"]).await;
    insertar_ausencia_con_estado(&pool, carla, empresa.soporte, hoy, "justificada").await;
    insertar_ausencia_con_estado(&pool, dani, empresa.ventas, hoy, "registrada").await;
    insertar_tardanza(&pool, eva, empresa.ventas, hoy, 20, "justificada").await;
    insertar_solicitud_de_dias(&pool, fabi, empresa.ventas, "vacaciones", "pendiente_rrhh", &[hoy]).await;

    let (estado, panel) = empresa.panel("").await;
    assert_eq!(estado, StatusCode::OK);
    assert_eq!(panel["hoy"], hoy.to_string());
    let grupos = panel["fuera_hoy"].as_array().expect("fuera_hoy");
    assert_eq!(grupos.len(), 2, "solo Soporte y Ventas tienen a alguien fuera: {grupos:?}");
    assert_eq!(grupos[0]["departamento"]["nombre"], "Soporte");
    assert_eq!(nombres(&grupos[0]["ausencias"]), ["Carla Prueba"]);
    assert!(grupos[0]["vacaciones"].as_array().unwrap().is_empty());
    assert_eq!(grupos[1]["departamento"]["nombre"], "Ventas");
    assert_eq!(nombres(&grupos[1]["vacaciones"]), ["Ana Prueba"]);
    assert_eq!(nombres(&grupos[1]["permisos"]), ["Beto Prueba"]);
    assert!(grupos[1]["ausencias"].as_array().unwrap().is_empty());
    // La lista de departamentos para el filtro trae todos, por nombre.
    let departamentos: Vec<&str> =
        panel["departamentos"].as_array().unwrap().iter().map(|d| d["nombre"].as_str().unwrap()).collect();
    assert_eq!(departamentos, ["Archivo", "Recursos Humanos", "Soporte", "Ventas"]);
}

#[sqlx::test(migrations = "./migrations")]
async fn panel_no_muestra_motivos(pool: MySqlPool) {
    let empresa = Empresa::armar(&pool).await;
    let hoy = hoy_en_panama();
    let ana = persona(&pool, &empresa.app, "Ana", Rol::Colaborador, Some(empresa.ventas)).await;
    let beto = persona(&pool, &empresa.app, "Beto", Rol::Colaborador, Some(empresa.ventas)).await;
    insertar_solicitud_de_dias(&pool, ana, empresa.ventas, "permiso_dia", "aprobada", &[hoy]).await;
    let ausencia = insertar_ausencia_con_estado(&pool, beto, empresa.ventas, hoy, "justificada").await;
    let motivo_id = motivo(&pool, "Enfermedad").await;
    sqlx::query("UPDATE incidencias SET motivo_id = ? WHERE id = ?").bind(motivo_id).bind(ausencia).execute(&pool).await.unwrap();

    let (estado, panel) = empresa.panel("").await;
    assert_eq!(estado, StatusCode::OK);
    assert_eq!(panel["fuera_hoy"][0]["permisos"].as_array().unwrap().len(), 1);
    assert_eq!(panel["fuera_hoy"][0]["ausencias"].as_array().unwrap().len(), 1);
    let texto = panel.to_string();
    for prohibido in ["tipo_permiso", "motivo", "Cita médica", "Enfermedad"] {
        assert!(!texto.contains(prohibido), "el panel no debe mostrar {prohibido}: {texto}");
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn ranking_cuenta_dias_y_minutos(pool: MySqlPool) {
    let empresa = Empresa::armar(&pool).await;
    let ana = persona(&pool, &empresa.app, "Ana", Rol::Colaborador, Some(empresa.ventas)).await;
    let beto = persona(&pool, &empresa.app, "Beto", Rol::Colaborador, Some(empresa.ventas)).await;
    insertar_ausencia_con_estado(&pool, ana, empresa.ventas, octubre(5), "injustificada").await;
    insertar_ausencia_con_estado(&pool, ana, empresa.ventas, octubre(6), "injustificada").await;
    insertar_ausencia_con_estado(&pool, ana, empresa.ventas, octubre(7), "justificada").await;
    insertar_tardanza(&pool, ana, empresa.ventas, octubre(8), 30, "justificada").await;
    insertar_tardanza(&pool, ana, empresa.ventas, octubre(9), 45, "injustificada").await;
    insertar_solicitud_de_dias(&pool, ana, empresa.ventas, "permiso_dia", "aprobada", &[octubre(12)]).await;
    insertar_permiso_por_horas(&pool, ana, empresa.ventas, "aprobada", octubre(13), &["09:00", "09:30", "10:00"]).await;
    insertar_ausencia_con_estado(&pool, beto, empresa.ventas, octubre(14), "injustificada").await;

    let (estado, panel) = empresa.panel("?anio=2026&mes=10").await;
    assert_eq!(estado, StatusCode::OK);
    assert_eq!(panel["periodo"], json!({"anio": 2026, "mes": 10, "desde": "2026-10-01", "hasta": "2026-10-31"}));
    let ranking = panel["ranking"].as_array().unwrap();
    assert_eq!(ranking.len(), 2);
    assert_eq!(ranking[0]["persona"]["nombre_completo"], "Ana Prueba");
    assert_eq!(ranking[1]["persona"]["nombre_completo"], "Beto Prueba");
    let linea = &ranking[0];
    assert_eq!(linea["departamento"], json!({"id": empresa.ventas, "nombre": "Ventas"}));
    assert_eq!(linea["ausencias_justificadas"], 1);
    assert_eq!(linea["ausencias_injustificadas"], 2);
    assert_eq!(linea["tardanzas"], 2);
    assert_eq!(linea["minutos_tardanza"], 75);
    assert_eq!(linea["dias_permiso"], "1.00");
    assert_eq!(linea["horas_permiso"], "1.50");
    assert_eq!(ranking[1]["ausencias_injustificadas"], 1);
    assert_eq!(ranking[1]["dias_permiso"], "0.00");
    assert_eq!(ranking[1]["horas_permiso"], "0.00");
}

#[sqlx::test(migrations = "./migrations")]
async fn ranking_solo_decididos_y_del_periodo(pool: MySqlPool) {
    let empresa = Empresa::armar(&pool).await;
    let ana = persona(&pool, &empresa.app, "Ana", Rol::Colaborador, Some(empresa.ventas)).await;
    let beto = persona(&pool, &empresa.app, "Beto", Rol::Colaborador, Some(empresa.ventas)).await;
    persona(&pool, &empresa.app, "Carla", Rol::Colaborador, Some(empresa.ventas)).await;
    // Nada de esto cuenta: ausencia y tardanza sin decidir, y permisos rechazado y pendientes.
    insertar_ausencia_con_estado(&pool, ana, empresa.ventas, octubre(5), "registrada").await;
    insertar_tardanza(&pool, ana, empresa.ventas, octubre(6), 30, "registrada").await;
    insertar_solicitud_de_dias(&pool, ana, empresa.ventas, "permiso_dia", "rechazada", &[octubre(7)]).await;
    insertar_solicitud_de_dias(&pool, ana, empresa.ventas, "permiso_dia", "pendiente_rrhh", &[octubre(8)]).await;
    insertar_permiso_por_horas(&pool, ana, empresa.ventas, "pendiente_supervisor", octubre(9), &["09:00"]).await;
    // Del 30 de octubre al 2 de noviembre: en octubre cuentan 2 días y en noviembre los otros 2.
    let fin = NaiveDate::from_ymd_opt(2026, 11, 2).unwrap();
    insertar_ausencia_larga(&pool, beto, empresa.ventas, octubre(30), fin, "injustificada").await;

    let (_, panel_de_octubre) = empresa.panel("?anio=2026&mes=10").await;
    let ranking = panel_de_octubre["ranking"].as_array().unwrap();
    assert_eq!(ranking.len(), 1, "Ana no tiene nada decidido y Carla nada: {ranking:?}");
    assert_eq!(ranking[0]["persona"]["nombre_completo"], "Beto Prueba");
    assert_eq!(ranking[0]["ausencias_injustificadas"], 2);
    let (_, panel_de_noviembre) = empresa.panel("?anio=2026&mes=11").await;
    assert_eq!(linea_de(&panel_de_noviembre, "Beto Prueba").unwrap()["ausencias_injustificadas"], 2);
    assert!(linea_de(&panel_de_noviembre, "Ana Prueba").is_none());
}

#[sqlx::test(migrations = "./migrations")]
async fn horas_extra_de_quincenas_cerradas(pool: MySqlPool) {
    let empresa = Empresa::armar(&pool).await;
    let ana = persona(&pool, &empresa.app, "Ana", Rol::Colaborador, Some(empresa.ventas)).await;
    let beto = persona(&pool, &empresa.app, "Beto", Rol::Colaborador, Some(empresa.soporte)).await;
    let carla = persona(&pool, &empresa.app, "Carla", Rol::Colaborador, None).await;

    let primera = insertar_planilla(&pool, empresa.rrhh_id, octubre(1), "cerrada").await;
    let recibo = insertar_recibo(&pool, primera, ana, Some("Ventas")).await;
    insertar_linea(&pool, recibo, "horas_extra", Some("4.0000"), "50.00", &[]).await;
    insertar_linea(&pool, recibo, "ajuste", None, "5.25", &[("tramo_horas_extra", 1), ("tramo_horas_extra", 2)]).await;
    // No suman: ajuste con un origen que no es tramo de horas extra, ajuste sin orígenes y otra clase de línea.
    insertar_linea(&pool, recibo, "ajuste", None, "7.00", &[("tramo_horas_extra", 3), ("incidencia", 1)]).await;
    insertar_linea(&pool, recibo, "ajuste", None, "9.00", &[]).await;
    insertar_linea(&pool, recibo, "bonos", None, "100.00", &[]).await;
    let recibo = insertar_recibo(&pool, primera, beto, Some("Soporte")).await;
    insertar_linea(&pool, recibo, "horas_extra", Some("2.5000"), "30.00", &[]).await;
    let recibo = insertar_recibo(&pool, primera, carla, None).await;
    insertar_linea(&pool, recibo, "horas_extra", Some("1.0000"), "12.00", &[]).await;

    let segunda = insertar_planilla(&pool, empresa.rrhh_id, octubre(16), "cerrada").await;
    let recibo = insertar_recibo(&pool, segunda, ana, Some("Ventas")).await;
    insertar_linea(&pool, recibo, "horas_extra", Some("1.0000"), "10.00", &[]).await;

    // No suman: un borrador de octubre y una quincena cerrada de noviembre.
    let borrador = insertar_planilla(&pool, empresa.rrhh_id, octubre(20), "borrador").await;
    let recibo = insertar_recibo(&pool, borrador, ana, Some("Ventas")).await;
    insertar_linea(&pool, recibo, "horas_extra", Some("8.0000"), "99.00", &[]).await;
    let primero_de_noviembre = NaiveDate::from_ymd_opt(2026, 11, 1).unwrap();
    let de_noviembre = insertar_planilla(&pool, empresa.rrhh_id, primero_de_noviembre, "cerrada").await;
    let recibo = insertar_recibo(&pool, de_noviembre, ana, Some("Ventas")).await;
    insertar_linea(&pool, recibo, "horas_extra", Some("8.0000"), "99.00", &[]).await;

    let (estado, panel) = empresa.panel("?anio=2026&mes=10").await;
    assert_eq!(estado, StatusCode::OK);
    assert_eq!(
        panel["horas_extra"],
        json!([
            {"departamento": "Sin departamento", "horas": "1.00", "monto_pagado": "12.00"},
            {"departamento": "Soporte", "horas": "2.50", "monto_pagado": "30.00"},
            {"departamento": "Ventas", "horas": "5.00", "monto_pagado": "65.25"},
        ])
    );
    let (_, panel_de_noviembre) = empresa.panel("?anio=2026&mes=11").await;
    assert_eq!(panel_de_noviembre["horas_extra"], json!([{"departamento": "Ventas", "horas": "8.00", "monto_pagado": "99.00"}]));
}

#[sqlx::test(migrations = "./migrations")]
async fn saldos_mayor_a_30_y_negativos(pool: MySqlPool) {
    let empresa = Empresa::armar(&pool).await;
    let ana = persona(&pool, &empresa.app, "Ana", Rol::Colaborador, Some(empresa.ventas)).await;
    let beto = persona(&pool, &empresa.app, "Beto", Rol::Supervisor, Some(empresa.ventas)).await;
    let carla = persona(&pool, &empresa.app, "Carla", Rol::Colaborador, Some(empresa.soporte)).await;
    let dani = persona(&pool, &empresa.app, "Dani", Rol::Colaborador, Some(empresa.ventas)).await;
    let eva = persona(&pool, &empresa.app, "Eva", Rol::Colaborador, Some(empresa.ventas)).await;
    let fabi = persona(&pool, &empresa.app, "Fabi", Rol::Colaborador, Some(empresa.ventas)).await;
    let gerardo = persona(&pool, &empresa.app, "Gerardo", Rol::Gerencia, None).await;
    ajustar_saldo(&pool, ana, empresa.rrhh_id, "40").await;
    ajustar_saldo(&pool, beto, empresa.rrhh_id, "34.5").await;
    ajustar_saldo(&pool, carla, empresa.rrhh_id, "-5").await;
    ajustar_saldo(&pool, dani, empresa.rrhh_id, "-2").await;
    ajustar_saldo(&pool, eva, empresa.rrhh_id, "30").await;
    ajustar_saldo(&pool, fabi, empresa.rrhh_id, "50").await;
    ajustar_saldo(&pool, gerardo, empresa.rrhh_id, "50").await;
    sqlx::query("UPDATE usuarios SET activo = FALSE WHERE id = ?").bind(fabi).execute(&pool).await.unwrap();

    let (estado, panel) = empresa.panel("").await;
    assert_eq!(estado, StatusCode::OK);
    let esperado = |pares: [(&str, &str); 2]| pares.map(|(n, d)| (n.to_string(), d.to_string())).to_vec();
    assert_eq!(saldos(&panel["saldos"]["mas_de_30"]), esperado([("Ana Prueba", "40.00"), ("Beto Prueba", "34.50")]));
    assert_eq!(saldos(&panel["saldos"]["negativos"]), esperado([("Carla Prueba", "-5.00"), ("Dani Prueba", "-2.00")]));
    assert_eq!(panel["saldos"]["mas_de_30"][0]["departamento"], json!({"id": empresa.ventas, "nombre": "Ventas"}));
}

#[sqlx::test(migrations = "./migrations")]
async fn pendientes_y_mas_de_48_horas(pool: MySqlPool) {
    let empresa = Empresa::armar(&pool).await;
    let ana = persona(&pool, &empresa.app, "Ana", Rol::Colaborador, Some(empresa.ventas)).await;
    let beto = persona(&pool, &empresa.app, "Beto", Rol::Colaborador, Some(empresa.ventas)).await;
    let carla = persona(&pool, &empresa.app, "Carla", Rol::Colaborador, Some(empresa.soporte)).await;
    let hace_49_horas = insertar_pendiente(&pool, ana, empresa.ventas, "pendiente_rrhh", 49).await;
    insertar_pendiente(&pool, beto, empresa.ventas, "pendiente_supervisor", 47).await;
    let hace_100_horas = insertar_pendiente(&pool, carla, empresa.soporte, "pendiente_supervisor", 100).await;
    insertar_pendiente(&pool, beto, empresa.ventas, "aprobada", 200).await;
    insertar_pendiente(&pool, beto, empresa.ventas, "rechazada", 200).await;

    let (estado, panel) = empresa.panel("").await;
    assert_eq!(estado, StatusCode::OK);
    assert_eq!(panel["pendientes"]["total"], 3);
    assert_eq!(panel["pendientes"]["mas_de_2_dias"], 2);
    let antiguas = panel["pendientes"]["antiguas"].as_array().unwrap();
    assert_eq!(antiguas.len(), 2);
    assert_eq!(antiguas[0]["id"], hace_100_horas);
    assert_eq!(antiguas[0]["dias_esperando"], 4);
    assert_eq!(antiguas[0]["estado"], "pendiente_supervisor");
    assert_eq!(antiguas[0]["tipo"], "vacaciones");
    assert_eq!(antiguas[0]["departamento"], json!({"id": empresa.soporte, "nombre": "Soporte"}));
    assert_eq!(antiguas[1]["id"], hace_49_horas);
    assert_eq!(antiguas[1]["dias_esperando"], 2);
    assert_eq!(antiguas[1]["persona"]["nombre_completo"], "Ana Prueba");
    assert_eq!(antiguas[1]["estado"], "pendiente_rrhh");
    let enviada = antiguas[1]["enviada_en"].as_str().unwrap();
    assert!(enviada.ends_with('Z') && enviada.len() == 24, "fecha UTC con milisegundos y Z: {enviada}");
}

#[sqlx::test(migrations = "./migrations")]
async fn filtro_por_departamento(pool: MySqlPool) {
    let empresa = Empresa::armar(&pool).await;
    let hoy = hoy_en_panama();
    let ana = persona(&pool, &empresa.app, "Ana", Rol::Colaborador, Some(empresa.ventas)).await;
    let carla = persona(&pool, &empresa.app, "Carla", Rol::Colaborador, Some(empresa.soporte)).await;
    // Dani trabajó en Soporte pero hoy está en Ventas: el ranking y los saldos usan su departamento actual.
    let dani = persona(&pool, &empresa.app, "Dani", Rol::Colaborador, Some(empresa.ventas)).await;

    insertar_solicitud_de_dias(&pool, ana, empresa.ventas, "vacaciones", "aprobada", &[hoy]).await;
    insertar_solicitud_de_dias(&pool, carla, empresa.soporte, "vacaciones", "aprobada", &[hoy]).await;
    insertar_ausencia_con_estado(&pool, ana, empresa.ventas, octubre(5), "injustificada").await;
    insertar_ausencia_con_estado(&pool, carla, empresa.soporte, octubre(5), "injustificada").await;
    insertar_ausencia_con_estado(&pool, dani, empresa.soporte, octubre(6), "justificada").await;
    // Ana ya tomó 1 día (sus vacaciones de hoy): con +41 le quedan 40.
    ajustar_saldo(&pool, ana, empresa.rrhh_id, "41").await;
    ajustar_saldo(&pool, carla, empresa.rrhh_id, "42").await;
    ajustar_saldo(&pool, dani, empresa.rrhh_id, "-3").await;
    insertar_pendiente(&pool, ana, empresa.ventas, "pendiente_rrhh", 60).await;
    insertar_pendiente(&pool, carla, empresa.soporte, "pendiente_rrhh", 60).await;
    let planilla = insertar_planilla(&pool, empresa.rrhh_id, octubre(1), "cerrada").await;
    let recibo = insertar_recibo(&pool, planilla, ana, Some("Ventas")).await;
    insertar_linea(&pool, recibo, "horas_extra", Some("4.0000"), "50.00", &[]).await;
    let recibo = insertar_recibo(&pool, planilla, carla, Some("Soporte")).await;
    insertar_linea(&pool, recibo, "horas_extra", Some("2.0000"), "20.00", &[]).await;

    let (estado, panel) = empresa.panel(&format!("?anio=2026&mes=10&departamento_id={}", empresa.ventas)).await;
    assert_eq!(estado, StatusCode::OK);
    let fuera = panel["fuera_hoy"].as_array().unwrap();
    assert_eq!(fuera.len(), 1);
    assert_eq!(fuera[0]["departamento"]["nombre"], "Ventas");
    let en_ranking: Vec<&str> =
        panel["ranking"].as_array().unwrap().iter().map(|l| l["persona"]["nombre_completo"].as_str().unwrap()).collect();
    assert_eq!(en_ranking, ["Ana Prueba", "Dani Prueba"]);
    assert_eq!(panel["horas_extra"], json!([{"departamento": "Ventas", "horas": "4.00", "monto_pagado": "50.00"}]));
    assert_eq!(saldos(&panel["saldos"]["mas_de_30"]), [("Ana Prueba".to_string(), "40.00".to_string())]);
    assert_eq!(saldos(&panel["saldos"]["negativos"]), [("Dani Prueba".to_string(), "-3.00".to_string())]);
    assert_eq!(panel["pendientes"]["total"], 1);
    assert_eq!(panel["pendientes"]["antiguas"][0]["persona"]["nombre_completo"], "Ana Prueba");
    // RRHH, de Soporte, está de vacaciones hoy: al pedir el panel como RRHH filtrando Ventas, Soporte no aparece.
    insertar_solicitud_de_dias(&pool, empresa.rrhh_id, empresa.soporte, "vacaciones", "aprobada", &[hoy]).await;
    let ruta = format!("/api/gerencia/panel?departamento_id={}", empresa.ventas);
    let (estado, _, como_rrhh) = pedir(&empresa.app, "GET", &ruta, Some(&empresa.cookie_rrhh), None).await;
    assert_eq!(estado, StatusCode::OK);
    let fuera = como_rrhh["fuera_hoy"].as_array().unwrap();
    assert_eq!(fuera.len(), 1, "solo Ventas: {fuera:?}");
    assert_eq!(fuera[0]["departamento"]["nombre"], "Ventas");
    // La lista de departamentos del filtro no se recorta (los dos de la prueba y Recursos Humanos, que ya viene de fábrica).
    assert_eq!(panel["departamentos"].as_array().unwrap().len(), 3);
}

#[sqlx::test(migrations = "./migrations")]
async fn periodo_invalido_y_departamento_inexistente(pool: MySqlPool) {
    let empresa = Empresa::armar(&pool).await;
    for consulta in ["?anio=2026&mes=13", "?anio=2026", "?mes=5", "?anio=1999&mes=5", "?anio=2026&mes=0"] {
        let (estado, cuerpo) = empresa.panel(consulta).await;
        assert_eq!(estado, StatusCode::BAD_REQUEST, "{consulta}");
        assert_eq!(cuerpo["error"], "periodo_invalido", "{consulta}");
    }
    let (estado, cuerpo) = empresa.panel("?departamento_id=999999").await;
    assert_eq!(estado, StatusCode::NOT_FOUND);
    assert_eq!(cuerpo["error"], "departamento_no_existe");
}

#[sqlx::test(migrations = "./migrations")]
async fn panel_vacio(pool: MySqlPool) {
    let empresa = Empresa::armar(&pool).await;
    let (estado, panel) = empresa.panel("").await;
    assert_eq!(estado, StatusCode::OK);
    assert_eq!(panel["fuera_hoy"], json!([]));
    assert_eq!(panel["ranking"], json!([]));
    assert_eq!(panel["horas_extra"], json!([]));
    assert_eq!(panel["saldos"], json!({"mas_de_30": [], "negativos": []}));
    assert_eq!(panel["pendientes"], json!({"total": 0, "mas_de_2_dias": 0, "antiguas": []}));
    assert_eq!(panel["departamentos"].as_array().unwrap().len(), 3);
}
