//! Pruebas de la API de planilla (rebanada 6, tarea 2): generar, recalcular y consultar el borrador de la quincena.
//! Patrón: pruebas de integración contra MariaDB real (`#[sqlx::test]`). Los registros se insertan directo en las
//! tablas con fechas fijas de octubre de 2026 (lunes a viernes, 11 días laborables por quincena, sin feriados).
//! Con salario 880 el día vale 40, la hora 5 y la quincena completa 440.

mod comun;

use std::collections::HashSet;

use axum::http::StatusCode;
use gestio_api::roles::Rol;
use serde_json::{json, Value};
use sqlx::MySqlPool;

use comun::planilla::{
    cerrar_directo, concepto, d, decimal, escenario, generar_quincena, insertar_ausencia_con_estado, insertar_horas_extra,
    insertar_permiso_de_dia, insertar_permiso_horas_sin_goce, insertar_tardanza, insertar_vacaciones, leer, octubre, pagar,
    recalcular, recibo_de, Escenario,
};
use comun::solicitudes::{persona_con_sesion, ultimo_evento};
use comun::pedir;

/// Ids de las personas con recibo.
fn personas_con_recibo(detalle: &Value) -> HashSet<u64> {
    detalle["recibos"].as_array().expect("recibos").iter().map(|recibo| recibo["persona"]["id"].as_u64().unwrap()).collect()
}

/// Genera la primera quincena de octubre y devuelve su detalle.
async fn generar_primera(e: &Escenario) -> Value {
    let (estado, detalle) = generar_quincena(&e.app, &e.rrhh.1, 2026, 10, "primera").await;
    assert_eq!(estado, StatusCode::CREATED, "{detalle}");
    detalle
}

#[sqlx::test]
async fn genera_borrador_con_quien_debe_entrar(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let gerencia = persona_con_sesion(&pool, &e.app, "ger@empresa.com", Rol::Gerencia, Some(e.dep)).await;
    let admin = persona_con_sesion(&pool, &e.app, "adm@empresa.com", Rol::Admin, None).await;
    let inactivo = persona_con_sesion(&pool, &e.app, "ina@empresa.com", Rol::Colaborador, Some(e.dep)).await;
    for id in [gerencia.0, admin.0, inactivo.0] {
        pagar(&pool, id, Some("880"), Some("2020-01-01")).await;
    }
    sqlx::query("UPDATE usuarios SET activo = FALSE WHERE id = ?").bind(inactivo.0).execute(&pool).await.unwrap();

    let detalle = generar_primera(&e).await;
    assert_eq!(detalle["tipo"], "quincena");
    assert_eq!(detalle["estado"], "borrador");
    assert_eq!(detalle["inicio"], "2026-10-01");
    assert_eq!(detalle["fin"], "2026-10-15");
    assert_eq!(detalle["etiqueta"], "1–15 oct 2026");
    assert_eq!(personas_con_recibo(&detalle), HashSet::from([e.colaborador.0, e.supervisor.0, e.rrhh.0]));
    let recibo = recibo_de(&detalle, e.colaborador.0);
    assert_eq!(decimal(&recibo["total_ingresos"]), d("440"));
    assert_eq!(decimal(&detalle["totales"]["ingresos"]), d("1320"));

    // La lista y el detalle por id dicen lo mismo.
    let (estado, lista) = leer(&e.app, &e.rrhh.1, "/api/planillas?tipo=quincena").await;
    assert_eq!(estado, StatusCode::OK);
    assert_eq!(lista.as_array().unwrap().len(), 1);
    assert_eq!(lista[0]["id"], detalle["id"]);
    assert_eq!(lista[0]["estado"], "borrador");
    let (estado, leida) = leer(&e.app, &e.rrhh.1, &format!("/api/planillas/{}", detalle["id"])).await;
    assert_eq!(estado, StatusCode::OK);
    assert_eq!(leida["totales"], detalle["totales"]);
}

#[sqlx::test]
async fn ordinario_vacaciones_y_descuentos_desde_los_registros(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let (col, dep) = (e.colaborador.0, e.dep);
    insertar_vacaciones(&pool, col, dep, "aprobada", octubre(5), octubre(7)).await; // 3 días
    insertar_permiso_de_dia(&pool, col, dep, "aprobada", false, octubre(8), octubre(8)).await; // 1 día sin goce
    insertar_ausencia_con_estado(&pool, col, dep, octubre(9), "injustificada").await; // 1 día
    insertar_tardanza(&pool, col, dep, octubre(12), 30, "injustificada").await; // 0.5 h
    insertar_permiso_horas_sin_goce(&pool, col, dep, octubre(13), "09:00", "11:00").await; // 2 h
    insertar_horas_extra(&pool, col, dep, "confirmada", &[(octubre(10), "2", "1.5")]).await; // 2 × 1.5 × 5

    let detalle = generar_primera(&e).await;
    let recibo = recibo_de(&detalle, col);
    assert_eq!(concepto(recibo, "salario_ordinario"), Some(d("320"))); // 440 − 120 de vacaciones
    assert_eq!(concepto(recibo, "vacaciones"), Some(d("120")));
    assert_eq!(concepto(recibo, "horas_extra"), Some(d("15")));
    assert_eq!(concepto(recibo, "ausencia"), Some(d("40")));
    assert_eq!(concepto(recibo, "tardanza"), Some(d("2.5")));
    assert_eq!(concepto(recibo, "permiso_horas"), Some(d("10")));
    assert_eq!(concepto(recibo, "permiso_dia"), Some(d("40")));
    assert_eq!(decimal(&recibo["total_ingresos"]), d("455"));
    assert_eq!(decimal(&recibo["total_descuentos"]), d("92.5"));
    assert_eq!(concepto(recibo, "css"), Some(d("35.34"))); // 9.75 % de 362.50
    assert_eq!(concepto(recibo, "seguro_educativo"), Some(d("4.53"))); // 1.25 %
    // El ISR se proyecta con el salario (880 × 13 = 11 440 al año), no con la base: (11 440 − 11 000) × 15 % / 26 = 2.54.
    assert_eq!(concepto(recibo, "isr"), Some(d("2.54")));
    assert_eq!(decimal(&recibo["deducciones"]), d("42.41")); // 35.34 + 4.53 + 2.54
    assert_eq!(decimal(&recibo["neto"]), d("320.09")); // 362.50 − 42.41
    assert_eq!(decimal(&recibo["dias_pagables"]), d("11"));
    assert_eq!(recibo["dias_pagables"], "11", "los días salen sin ceros sobrantes");
}

#[sqlx::test]
async fn solo_entran_registros_decididos(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let (col, dep) = (e.colaborador.0, e.dep);
    insertar_vacaciones(&pool, col, dep, "pendiente_rrhh", octubre(5), octubre(5)).await;
    insertar_vacaciones(&pool, col, dep, "rechazada", octubre(6), octubre(6)).await;
    insertar_permiso_de_dia(&pool, col, dep, "pendiente_rrhh", false, octubre(7), octubre(7)).await;
    insertar_permiso_de_dia(&pool, col, dep, "aprobada", true, octubre(8), octubre(8)).await; // con goce: no descuenta
    insertar_ausencia_con_estado(&pool, col, dep, octubre(9), "registrada").await;
    insertar_ausencia_con_estado(&pool, col, dep, octubre(12), "justificada").await;
    insertar_tardanza(&pool, col, dep, octubre(13), 45, "justificada").await;
    insertar_horas_extra(&pool, col, dep, "pendiente_rrhh", &[(octubre(10), "2", "1.5")]).await;
    insertar_horas_extra(&pool, col, dep, "rechazada", &[(octubre(11), "2", "1.5")]).await;

    let detalle = generar_primera(&e).await;
    let recibo = recibo_de(&detalle, col);
    assert_eq!(concepto(recibo, "salario_ordinario"), Some(d("440")));
    let conceptos = recibo["conceptos"].as_object().unwrap();
    for clase in ["vacaciones", "horas_extra", "ausencia", "tardanza", "permiso_horas", "permiso_dia"] {
        assert!(!conceptos.contains_key(clase), "no debía haber {clase}: {conceptos:?}");
    }
    assert_eq!(decimal(&recibo["total_descuentos"]), d("0"));
}

#[sqlx::test]
async fn horas_extra_por_tramo_y_fecha(pool: MySqlPool) {
    let e = escenario(&pool).await;
    // Un registro que empieza el 15 y termina el 16: cada tramo cuenta en su fecha.
    insertar_horas_extra(&pool, e.colaborador.0, e.dep, "confirmada", &[(octubre(15), "2", "1.5"), (octubre(16), "4", "2")]).await;

    let primera = generar_primera(&e).await;
    let recibo = recibo_de(&primera, e.colaborador.0);
    assert_eq!(concepto(recibo, "horas_extra"), Some(d("15"))); // solo el tramo del 15: 2 × 1.5 × 5
    cerrar_directo(&pool, primera["id"].as_u64().unwrap(), e.rrhh.0).await;

    let (estado, segunda) = generar_quincena(&e.app, &e.rrhh.1, 2026, 10, "segunda").await;
    assert_eq!(estado, StatusCode::CREATED, "{segunda}");
    let recibo = recibo_de(&segunda, e.colaborador.0);
    assert_eq!(concepto(recibo, "horas_extra"), Some(d("40"))); // solo el tramo del 16: 4 × 2 × 5
}

#[sqlx::test]
async fn vacacion_que_cruza_dos_quincenas_se_parte(pool: MySqlPool) {
    let e = escenario(&pool).await;
    // Del miércoles 14 al lunes 19: 14 y 15 caen en la primera; 16 y 19 en la segunda (17 y 18 son fin de semana).
    insertar_vacaciones(&pool, e.colaborador.0, e.dep, "aprobada", octubre(14), octubre(19)).await;
    let primera = generar_primera(&e).await;
    let recibo = recibo_de(&primera, e.colaborador.0);
    assert_eq!(concepto(recibo, "vacaciones"), Some(d("80")));
    assert_eq!(concepto(recibo, "salario_ordinario"), Some(d("360")));
    cerrar_directo(&pool, primera["id"].as_u64().unwrap(), e.rrhh.0).await;

    let (_, segunda) = generar_quincena(&e.app, &e.rrhh.1, 2026, 10, "segunda").await;
    let recibo = recibo_de(&segunda, e.colaborador.0);
    assert_eq!(concepto(recibo, "vacaciones"), Some(d("80")));
    assert_eq!(concepto(recibo, "salario_ordinario"), Some(d("360")));
}

#[sqlx::test]
async fn ingreso_a_mitad_paga_desde_el_ingreso(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let nuevo = persona_con_sesion(&pool, &e.app, "nuevo@empresa.com", Rol::Colaborador, Some(e.dep)).await;
    pagar(&pool, nuevo.0, Some("880"), Some("2026-10-08")).await;
    let posterior = persona_con_sesion(&pool, &e.app, "tarde@empresa.com", Rol::Colaborador, Some(e.dep)).await;
    pagar(&pool, posterior.0, Some("880"), Some("2026-10-20")).await;

    let detalle = generar_primera(&e).await;
    let recibo = recibo_de(&detalle, nuevo.0);
    // 8, 9, 12, 13, 14 y 15 de octubre: 6 días laborables a 40.
    assert_eq!(decimal(&recibo["dias_pagables"]), d("6"));
    assert_eq!(concepto(recibo, "salario_ordinario"), Some(d("240")));
    assert!(!personas_con_recibo(&detalle).contains(&posterior.0), "quien ingresa después de la quincena no entra");
}

#[sqlx::test]
async fn sin_salario_sin_departamento_y_sin_ingreso_avisan(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let sin_salario = persona_con_sesion(&pool, &e.app, "ss@empresa.com", Rol::Colaborador, Some(e.dep)).await;
    pagar(&pool, sin_salario.0, None, Some("2020-01-01")).await;
    let sin_dep = persona_con_sesion(&pool, &e.app, "sd@empresa.com", Rol::Colaborador, None).await;
    pagar(&pool, sin_dep.0, Some("880"), Some("2020-01-01")).await;
    let sin_ingreso = persona_con_sesion(&pool, &e.app, "si@empresa.com", Rol::Colaborador, Some(e.dep)).await;
    pagar(&pool, sin_ingreso.0, Some("880"), None).await;

    let detalle = generar_primera(&e).await;
    let ids = |lista: &Value| -> Vec<u64> { lista.as_array().unwrap().iter().map(|p| p["id"].as_u64().unwrap()).collect() };
    assert_eq!(ids(&detalle["avisos"]["sin_salario"]), vec![sin_salario.0]);
    assert_eq!(ids(&detalle["avisos"]["sin_departamento"]), vec![sin_dep.0]);

    for persona in [sin_salario.0, sin_dep.0] {
        let recibo = recibo_de(&detalle, persona);
        assert_eq!(decimal(&recibo["neto"]), d("0"));
        assert_eq!(decimal(&recibo["total_ingresos"]), d("0"));
        assert_eq!(recibo["advertencias"].as_array().unwrap().len(), 1, "{recibo}");
    }
    let recibo = recibo_de(&detalle, sin_ingreso.0);
    assert_eq!(concepto(recibo, "salario_ordinario"), Some(d("440")));
    assert_eq!(recibo["advertencias"].as_array().unwrap().len(), 1, "{recibo}");
}

#[sqlx::test]
async fn recalcular_toma_el_salario_nuevo(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let detalle = generar_primera(&e).await;
    let id = detalle["id"].as_u64().unwrap();
    pagar(&pool, e.colaborador.0, Some("1100"), Some("2020-01-01")).await;
    sqlx::query(
        "INSERT INTO bonos (planilla_id, persona_id, concepto, monto, creado_por, creado_en, actualizado_en) \
         VALUES (?, ?, 'Meta de ventas', 50, ?, UTC_TIMESTAMP(3), UTC_TIMESTAMP(3))",
    )
    .bind(id)
    .bind(e.colaborador.0)
    .bind(e.rrhh.0)
    .execute(&pool)
    .await
    .unwrap();

    let (estado, nuevo) = recalcular(&e.app, &e.rrhh.1, id).await;
    assert_eq!(estado, StatusCode::OK, "{nuevo}");
    let recibo = recibo_de(&nuevo, e.colaborador.0);
    assert_eq!(concepto(recibo, "salario_ordinario"), Some(d("550")));
    assert_eq!(concepto(recibo, "bonos"), Some(d("50")), "el bono se conserva al recalcular");
    assert_eq!(decimal(&recibo["total_ingresos"]), d("600"));
    // Recalcular no duplica recibos ni líneas.
    assert_eq!(nuevo["recibos"].as_array().unwrap().len(), 3);
    let (lineas,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM lineas_recibo l JOIN recibos r ON r.id = l.recibo_id WHERE r.planilla_id = ? AND r.persona_id = ? AND l.clase = 'salario_ordinario'",
    )
    .bind(id)
    .bind(e.colaborador.0)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(lineas, 1);
}

#[sqlx::test]
async fn quincena_futura_400(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let (estado, cuerpo) = generar_quincena(&e.app, &e.rrhh.1, 2027, 3, "primera").await;
    assert_eq!(estado, StatusCode::BAD_REQUEST);
    assert_eq!(cuerpo["error"], "quincena_futura");
}

#[sqlx::test]
async fn segundo_borrador_409(pool: MySqlPool) {
    let e = escenario(&pool).await;
    generar_primera(&e).await;
    let (estado, cuerpo) = generar_quincena(&e.app, &e.rrhh.1, 2026, 10, "segunda").await;
    assert_eq!(estado, StatusCode::CONFLICT);
    assert_eq!(cuerpo["error"], "ya_hay_borrador");
}

#[sqlx::test]
async fn no_es_la_siguiente_409(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let primera = generar_primera(&e).await;
    cerrar_directo(&pool, primera["id"].as_u64().unwrap(), e.rrhh.0).await;

    let (estado, cuerpo) = generar_quincena(&e.app, &e.rrhh.1, 2026, 11, "primera").await;
    assert_eq!(estado, StatusCode::CONFLICT);
    assert_eq!(cuerpo["error"], "no_es_la_siguiente");
    let (estado, cuerpo) = generar_quincena(&e.app, &e.rrhh.1, 2026, 10, "primera").await;
    assert_eq!(estado, StatusCode::CONFLICT);
    assert_eq!(cuerpo["error"], "ya_existe");
    let (estado, _) = generar_quincena(&e.app, &e.rrhh.1, 2026, 10, "segunda").await;
    assert_eq!(estado, StatusCode::CREATED, "la siguiente sí se puede");
}

#[sqlx::test]
async fn trazabilidad_por_linea(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let (col, dep) = (e.colaborador.0, e.dep);
    let primero = insertar_horas_extra(&pool, col, dep, "confirmada", &[(octubre(10), "2", "1.5")]).await;
    let segundo = insertar_horas_extra(&pool, col, dep, "confirmada", &[(octubre(11), "1", "1.5")]).await;
    let ausencia = insertar_ausencia_con_estado(&pool, col, dep, octubre(9), "injustificada").await;
    let detalle = generar_primera(&e).await;

    let ruta = format!("/api/planillas/{}/recibos/{col}", detalle["id"]);
    let (estado, recibo) = leer(&e.app, &e.rrhh.1, &ruta).await;
    assert_eq!(estado, StatusCode::OK, "{recibo}");
    assert_eq!(recibo["persona"]["nombre_completo"], "Ana Prueba");
    assert_eq!(recibo["empresa"]["nombre"], "Gestio Libre S.A.");
    assert_eq!(recibo["planilla"]["etiqueta"], "1–15 oct 2026");
    assert_eq!(recibo["tipo_jornada"], "diurna");
    let lineas = recibo["lineas"].as_array().unwrap();
    let horas = lineas.iter().find(|linea| linea["clase"] == "horas_extra").expect("línea de horas extra");
    assert_eq!(decimal(&horas["cantidad"]), d("3"));
    assert_eq!(horas["cantidad"], "3", "la cantidad sale sin ceros sobrantes");
    assert_eq!(decimal(&horas["monto"]), d("22.5")); // (2 + 1) × 1.5 × 5
    assert_eq!(horas["origenes"]["cantidad_registros"], 2);
    let registros = horas["origenes"]["registros"].as_array().unwrap();
    assert!(registros.iter().all(|r| r["tipo_registro"] == "tramo_horas_extra" && r["con_efecto"] == true));
    let fechas: Vec<&str> = registros.iter().map(|r| r["fecha"].as_str().unwrap()).collect();
    assert_eq!(fechas, vec!["2026-10-10", "2026-10-11"]);
    let _ = (primero, segundo);
    let falta = lineas.iter().find(|linea| linea["clase"] == "ausencia").expect("línea de ausencia");
    assert_eq!(falta["origenes"]["registros"][0]["tipo_registro"], "incidencia");
    assert_eq!(falta["origenes"]["registros"][0]["registro_id"], ausencia);
    assert_eq!(falta["origenes"]["registros"][0]["fecha"], "2026-10-09");

    // Otra persona no aparece en esta ruta con un id inexistente.
    let (estado, _) = leer(&e.app, &e.rrhh.1, &format!("/api/planillas/{}/recibos/999999", detalle["id"])).await;
    assert_eq!(estado, StatusCode::NOT_FOUND);
}

#[sqlx::test]
async fn solo_rrhh(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let gerencia = persona_con_sesion(&pool, &e.app, "ger@empresa.com", Rol::Gerencia, Some(e.dep)).await;
    let admin = persona_con_sesion(&pool, &e.app, "adm@empresa.com", Rol::Admin, None).await;
    let detalle = generar_primera(&e).await;
    let id = detalle["id"].as_u64().unwrap();
    for cookie in [&e.colaborador.1, &e.supervisor.1, &gerencia.1, &admin.1] {
        let (estado, _) = generar_quincena(&e.app, cookie, 2026, 10, "segunda").await;
        assert_eq!(estado, StatusCode::FORBIDDEN);
        let (estado, _) = recalcular(&e.app, cookie, id).await;
        assert_eq!(estado, StatusCode::FORBIDDEN);
        for ruta in [
            "/api/planillas".to_string(),
            format!("/api/planillas/{id}"),
            format!("/api/planillas/{id}/recibos/{}", e.colaborador.0),
        ] {
            let (estado, _) = leer(&e.app, cookie, &ruta).await;
            assert_eq!(estado, StatusCode::FORBIDDEN, "{ruta}");
        }
    }
    let (estado, _, _) = pedir(&e.app, "GET", "/api/planillas", None, None).await;
    assert_eq!(estado, StatusCode::UNAUTHORIZED);
    let (estado, _, _) = pedir(&e.app, "POST", "/api/planillas/quincenas", None, Some(json!({"anio": 2026, "mes": 10, "mitad": "primera"}))).await;
    assert_eq!(estado, StatusCode::UNAUTHORIZED);
}

#[sqlx::test]
async fn generar_y_recalcular_se_auditan(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let detalle = generar_primera(&e).await;
    let id = detalle["id"].as_u64().unwrap();
    let (nuevo, actor) = ultimo_evento(&pool, "planilla_generada").await;
    assert_eq!(actor, Some(e.rrhh.0));
    let nuevo = nuevo.expect("valor nuevo");
    assert_eq!(nuevo["inicio"], "2026-10-01");
    assert_eq!(nuevo["recibos"], 3);

    let (estado, _) = recalcular(&e.app, &e.rrhh.1, id).await;
    assert_eq!(estado, StatusCode::OK);
    let (nuevo, actor) = ultimo_evento(&pool, "planilla_recalculada").await;
    assert_eq!(actor, Some(e.rrhh.0));
    assert_eq!(nuevo.expect("valor nuevo")["recibos"], 3);
    let (entidad,): (String,) =
        sqlx::query_as("SELECT entidad FROM auditoria WHERE accion = 'planilla_recalculada' ORDER BY id DESC LIMIT 1")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(entidad, "planillas");
}

#[sqlx::test]
async fn recalcular_con_origenes_conserva_la_cantidad_de_registros(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let (col, dep) = (e.colaborador.0, e.dep);
    insertar_horas_extra(&pool, col, dep, "confirmada", &[(octubre(10), "2", "1.5"), (octubre(11), "1", "1.5")]).await;
    let detalle = generar_primera(&e).await;
    let id = detalle["id"].as_u64().unwrap();
    let ruta = format!("/api/planillas/{id}/recibos/{col}");
    let (_, antes) = leer(&e.app, &e.rrhh.1, &ruta).await;

    let (estado, _) = recalcular(&e.app, &e.rrhh.1, id).await;
    assert_eq!(estado, StatusCode::OK);
    let (_, despues) = leer(&e.app, &e.rrhh.1, &ruta).await;
    let cantidad = |recibo: &Value| {
        let horas = recibo["lineas"].as_array().unwrap().iter().find(|l| l["clase"] == "horas_extra").unwrap().clone();
        horas["origenes"]["cantidad_registros"].clone()
    };
    assert_eq!(cantidad(&antes), 2);
    assert_eq!(cantidad(&despues), 2);
}

#[sqlx::test]
async fn planilla_desconocida_404(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let (estado, _) = leer(&e.app, &e.rrhh.1, "/api/planillas/999999").await;
    assert_eq!(estado, StatusCode::NOT_FOUND);
    let (estado, _) = recalcular(&e.app, &e.rrhh.1, 999_999).await;
    assert_eq!(estado, StatusCode::NOT_FOUND);
}

#[sqlx::test]
async fn filtro_de_tipo_invalido_400(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let (estado, cuerpo) = leer(&e.app, &e.rrhh.1, "/api/planillas?tipo=mensual").await;
    assert_eq!(estado, StatusCode::BAD_REQUEST);
    assert_eq!(cuerpo["error"], "tipo_invalido");
}

#[sqlx::test]
async fn departamento_sin_horario_no_aborta_y_avisa(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let vacio = comun::solicitudes::departamento(&pool, "Sin horario", None, 5, 5).await;
    let persona = persona_con_sesion(&pool, &e.app, "vacio@empresa.com", Rol::Colaborador, Some(vacio)).await;
    pagar(&pool, persona.0, Some("880"), Some("2020-01-01")).await;
    sqlx::query("DELETE FROM horarios_base WHERE departamento_id = ?").bind(vacio).execute(&pool).await.unwrap();

    let detalle = generar_primera(&e).await;
    let recibo = recibo_de(&detalle, persona.0);
    assert_eq!(decimal(&recibo["neto"]), d("0"));
    assert_eq!(recibo["advertencias"].as_array().unwrap().len(), 1, "{recibo}");
    let ids: Vec<u64> =
        detalle["avisos"]["sin_departamento"].as_array().unwrap().iter().map(|p| p["id"].as_u64().unwrap()).collect();
    assert_eq!(ids, vec![persona.0]);
}

#[sqlx::test]
async fn omisiones_del_recolector_dejan_advertencia(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let (col, dep) = (e.colaborador.0, e.dep);
    let tardanza = insertar_tardanza(&pool, col, dep, octubre(12), 30, "injustificada").await;
    sqlx::query("UPDATE incidencias SET minutos = NULL WHERE id = ?").bind(tardanza).execute(&pool).await.unwrap();
    let permiso = insertar_permiso_horas_sin_goce(&pool, col, dep, octubre(13), "09:00", "11:00").await;
    sqlx::query("UPDATE solicitudes SET hora_inicio = NULL, hora_fin = NULL WHERE id = ?")
        .bind(permiso)
        .execute(&pool)
        .await
        .unwrap();

    let detalle = generar_primera(&e).await;
    let recibo = recibo_de(&detalle, col);
    assert_eq!(recibo["advertencias"].as_array().unwrap().len(), 2, "{recibo}");
}
