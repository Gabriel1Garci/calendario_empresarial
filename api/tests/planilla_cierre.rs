//! Pruebas de la API de planilla (rebanada 6, tarea 3): bonos, cierre inmutable, ajustes por registros tardíos y
//! parámetros. Patrón: pruebas de integración contra MariaDB real (`#[sqlx::test]`) con registros insertados directo
//! en fechas fijas de octubre de 2026 (11 días laborables por quincena; con salario 880 el día vale 40 y la hora 5).

mod comun;

use axum::http::StatusCode;
use gestio_api::roles::Rol;
use rust_decimal::Decimal;
use serde_json::{Value, json};
use sqlx::MySqlPool;

use comun::pedir;
use comun::planilla::{
    Escenario, concepto, d, decimal, escenario, generar_quincena, insertar_ausencia_con_estado, insertar_horas_extra,
    insertar_permiso_de_dia, insertar_permiso_horas_sin_goce, insertar_permiso_horas_sin_goce_entre, insertar_tardanza, insertar_vacaciones, leer, octubre,
    pagar, recalcular, recibo_de,
};
use comun::solicitudes::{persona_con_sesion, ultimo_evento};

/// Genera una quincena por la API y comprueba que salió bien.
async fn generar(e: &Escenario, mes: u32, mitad: &str) -> Value {
    let (estado, detalle) = generar_quincena(&e.app, &e.rrhh.1, 2026, mes, mitad).await;
    assert_eq!(estado, StatusCode::CREATED, "{detalle}");
    detalle
}

/// Pide cerrar una planilla.
async fn cerrar(e: &Escenario, id: u64) -> (StatusCode, Value) {
    let (estado, _, json) = pedir(&e.app, "POST", &format!("/api/planillas/{id}/cerrar"), Some(&e.rrhh.1), None).await;
    (estado, json)
}

/// Genera y cierra una quincena de octubre; devuelve su id.
async fn generar_y_cerrar(e: &Escenario, mitad: &str) -> u64 {
    let id = generar(e, 10, mitad).await["id"].as_u64().unwrap();
    let (estado, cuerpo) = cerrar(e, id).await;
    assert_eq!(estado, StatusCode::OK, "{cuerpo}");
    id
}

/// Carga un bono por la API.
async fn bono(e: &Escenario, planilla: u64, persona: u64, concepto: &str, monto: &str) -> (StatusCode, Value) {
    let cuerpo = json!({"persona_id": persona, "concepto": concepto, "monto": monto});
    let (estado, _, json) =
        pedir(&e.app, "POST", &format!("/api/planillas/{planilla}/bonos"), Some(&e.rrhh.1), Some(cuerpo)).await;
    (estado, json)
}

/// Línea de una clase dentro de un `Recibo`.
fn linea<'a>(recibo: &'a Value, clase: &str) -> &'a Value {
    recibo["lineas"]
        .as_array()
        .expect("líneas")
        .iter()
        .find(|linea| linea["clase"] == clase)
        .unwrap_or_else(|| panic!("no hay línea {clase}: {recibo}"))
}

/// Recibo (`Recibo`, no el resumen) de una persona.
async fn recibo_completo(e: &Escenario, planilla: u64, persona: u64) -> Value {
    let (estado, recibo) = leer(&e.app, &e.rrhh.1, &format!("/api/planillas/{planilla}/recibos/{persona}")).await;
    assert_eq!(estado, StatusCode::OK, "{recibo}");
    recibo
}

#[sqlx::test]
async fn bono_entra_gravable_y_con_detalle(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let id = generar(&e, 10, "primera").await["id"].as_u64().unwrap();
    let (estado, recibo) = bono(&e, id, e.colaborador.0, "Productividad", "50.00").await;
    assert_eq!(estado, StatusCode::CREATED, "{recibo}");
    assert_eq!(decimal(&linea(&recibo, "bonos")["monto"]), d("50"));
    assert_eq!(linea(&recibo, "bonos")["detalle"][0]["concepto"], "Productividad");
    assert_eq!(decimal(&linea(&recibo, "bonos")["detalle"][0]["monto"]), d("50"));
    assert_eq!(recibo["bonos"][0]["concepto"], "Productividad");
    assert_eq!(decimal(&recibo["total_ingresos"]), d("490"));
    assert_eq!(decimal(&recibo["css"]), d("47.78")); // 9.75 % de 490: el bono es gravable
    assert_eq!(decimal(&recibo["seguro_educativo"]), d("6.13"));
    assert!(recibo["saldo_vacaciones"].is_null(), "el saldo se copia solo al cerrar");
    let (_, detalle) = leer(&e.app, &e.rrhh.1, &format!("/api/planillas/{id}")).await;
    assert_eq!(decimal(&recibo_de(&detalle, e.colaborador.0)["conceptos"]["bonos"]), d("50"));
}

#[sqlx::test]
async fn editar_y_quitar_bono(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let id = generar(&e, 10, "primera").await["id"].as_u64().unwrap();
    let (_, creado) = bono(&e, id, e.colaborador.0, "Productividad", "50.00").await;
    let bono_id = creado["bonos"][0]["id"].as_u64().unwrap();
    let ruta = format!("/api/planillas/{id}/bonos/{bono_id}");

    let (estado, _, editado) =
        pedir(&e.app, "PUT", &ruta, Some(&e.rrhh.1), Some(json!({"concepto": "Meta", "monto": "75.00"}))).await;
    assert_eq!(estado, StatusCode::OK, "{editado}");
    assert_eq!(editado["bonos"][0]["concepto"], "Meta");
    assert_eq!(decimal(&editado["total_ingresos"]), d("515"));

    let (estado, _, quitado) = pedir(&e.app, "DELETE", &ruta, Some(&e.rrhh.1), None).await;
    assert_eq!(estado, StatusCode::OK, "{quitado}");
    assert!(quitado["bonos"].as_array().unwrap().is_empty());
    assert_eq!(decimal(&quitado["total_ingresos"]), d("440"));
    assert!(quitado["lineas"].as_array().unwrap().iter().all(|l| l["clase"] != "bonos"));

    let (estado, _, cuerpo) = pedir(&e.app, "DELETE", &ruta, Some(&e.rrhh.1), None).await;
    assert_eq!(estado, StatusCode::NOT_FOUND, "{cuerpo}");
    let (estado, _, _) =
        pedir(&e.app, "PUT", &ruta, Some(&e.rrhh.1), Some(json!({"concepto": "Meta", "monto": "75.00"}))).await;
    assert_eq!(estado, StatusCode::NOT_FOUND);
}

#[sqlx::test]
async fn bono_invalido_400(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let id = generar(&e, 10, "primera").await["id"].as_u64().unwrap();
    for monto in ["0", "-5", "10.123", "99999999999.00"] {
        let (estado, cuerpo) = bono(&e, id, e.colaborador.0, "Bono", monto).await;
        assert_eq!(estado, StatusCode::BAD_REQUEST, "{monto}: {cuerpo}");
        assert_eq!(cuerpo["error"], "monto_invalido", "{monto}");
    }
    for texto in ["", "   ", &"x".repeat(101)] {
        let (estado, cuerpo) = bono(&e, id, e.colaborador.0, texto, "10.00").await;
        assert_eq!(estado, StatusCode::BAD_REQUEST, "{cuerpo}");
        assert_eq!(cuerpo["error"], "concepto_invalido");
    }
}

#[sqlx::test]
async fn bono_a_persona_fuera_404(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let gerencia = persona_con_sesion(&pool, &e.app, "ger@empresa.com", Rol::Gerencia, Some(e.dep)).await;
    let id = generar(&e, 10, "primera").await["id"].as_u64().unwrap();
    for persona in [gerencia.0, 999_999] {
        let (estado, cuerpo) = bono(&e, id, persona, "Bono", "10.00").await;
        assert_eq!(estado, StatusCode::NOT_FOUND, "{cuerpo}");
    }
    let (estado, _) = bono(&e, 999_999, e.colaborador.0, "Bono", "10.00").await;
    assert_eq!(estado, StatusCode::NOT_FOUND);
}

#[sqlx::test]
async fn bonos_en_el_xiii_mes_409(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let decimo = sqlx::query(
        "INSERT INTO planillas (tipo, anio, partida, inicio, fin, estado, generada_por, generada_en, recalculada_en) \
         VALUES ('decimo', 2026, 1, '2026-04-15', '2026-04-15', 'borrador', ?, UTC_TIMESTAMP(3), UTC_TIMESTAMP(3))",
    )
    .bind(e.rrhh.0)
    .execute(&pool)
    .await
    .unwrap()
    .last_insert_id();
    let (estado, cuerpo) = bono(&e, decimo, e.colaborador.0, "Bono", "10.00").await;
    assert_eq!(estado, StatusCode::CONFLICT, "{cuerpo}");
    assert_eq!(cuerpo["error"], "no_admite_bonos");
}

#[sqlx::test]
async fn cerrar_copia_valores_y_saldo(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let id = generar(&e, 10, "primera").await["id"].as_u64().unwrap();
    assert!(recibo_completo(&e, id, e.colaborador.0).await["saldo_vacaciones"].is_null());

    let (estado, detalle) = cerrar(&e, id).await;
    assert_eq!(estado, StatusCode::OK, "{detalle}");
    assert_eq!(detalle["estado"], "cerrada");
    assert_eq!(decimal(&detalle["totales"]["ingresos"]), d("1320"));
    let recibo = recibo_completo(&e, id, e.colaborador.0).await;
    assert_eq!(recibo["planilla"]["estado"], "cerrada");
    let saldo = decimal(&recibo["saldo_vacaciones"]);
    let mut conexion = pool.acquire().await.unwrap();
    // La columna guarda 2 decimales (mitad lejos de cero); el saldo calculado trae todos.
    let esperado = gestio_api::saldo::servicio::saldo_de(&mut conexion, e.colaborador.0).await.unwrap().disponibles;
    let esperado = esperado.round_dp_with_strategy(2, rust_decimal::RoundingStrategy::MidpointAwayFromZero);
    assert_eq!(saldo, esperado);
    let (configuracion, cerrada_por): (String, Option<u64>) =
        sqlx::query_as("SELECT CAST(configuracion AS CHAR), cerrada_por FROM planillas WHERE id = ?")
            .bind(id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(configuracion.contains("porcentaje_css"), "{configuracion}");
    assert_eq!(cerrada_por, Some(e.rrhh.0));
}

#[sqlx::test]
async fn cerrada_no_cambia_con_salario_horario_ni_parametros(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let id = generar(&e, 10, "primera").await["id"].as_u64().unwrap();
    bono(&e, id, e.colaborador.0, "Productividad", "50.00").await;
    let (estado, _) = cerrar(&e, id).await;
    assert_eq!(estado, StatusCode::OK);
    let (_, detalle_antes) = leer(&e.app, &e.rrhh.1, &format!("/api/planillas/{id}")).await;
    let recibo_antes = recibo_completo(&e, id, e.colaborador.0).await;

    pagar(&pool, e.colaborador.0, Some("2000"), Some("2020-01-01")).await;
    sqlx::query("UPDATE horarios_base SET hora_salida = '15:00' WHERE departamento_id = ?")
        .bind(e.dep)
        .execute(&pool)
        .await
        .unwrap();
    let (_, mut parametros) = leer(&e.app, &e.rrhh.1, "/api/catalogos/planilla").await;
    parametros["porcentaje_css"] = json!("0.05");
    parametros["empresa_nombre"] = json!("Otra S.A.");
    let (estado, _, cuerpo) = pedir(&e.app, "PUT", "/api/catalogos/planilla", Some(&e.rrhh.1), Some(parametros)).await;
    assert_eq!(estado, StatusCode::OK, "{cuerpo}");

    let (estado, cuerpo) = recalcular(&e.app, &e.rrhh.1, id).await;
    assert_eq!(estado, StatusCode::CONFLICT, "{cuerpo}");
    let (_, detalle_despues) = leer(&e.app, &e.rrhh.1, &format!("/api/planillas/{id}")).await;
    assert_eq!(detalle_antes, detalle_despues);
    assert_eq!(recibo_antes, recibo_completo(&e, id, e.colaborador.0).await);
    assert_eq!(recibo_antes["empresa"]["nombre"], "Gestio Libre S.A.");
}

#[sqlx::test]
async fn cerrar_antes_del_fin_409(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let id = generar(&e, 10, "primera").await["id"].as_u64().unwrap();
    // La quincena "aún no termina": se corre su fin a unos días en el futuro.
    sqlx::query("UPDATE planillas SET fin = DATE_ADD(CURDATE(), INTERVAL 5 DAY) WHERE id = ?")
        .bind(id)
        .execute(&pool)
        .await
        .unwrap();
    let (estado, cuerpo) = cerrar(&e, id).await;
    assert_eq!(estado, StatusCode::CONFLICT);
    assert_eq!(cuerpo["error"], "aun_no_se_puede_cerrar");
}

#[sqlx::test]
async fn cerrar_planilla_desconocida_404(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let (estado, _) = cerrar(&e, 999_999).await;
    assert_eq!(estado, StatusCode::NOT_FOUND);
}

#[sqlx::test]
async fn cerrar_sin_salario_409_con_lista(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let sin_salario = persona_con_sesion(&pool, &e.app, "ss@empresa.com", Rol::Colaborador, Some(e.dep)).await;
    pagar(&pool, sin_salario.0, None, Some("2020-01-01")).await;
    let sin_dep = persona_con_sesion(&pool, &e.app, "sd@empresa.com", Rol::Colaborador, None).await;
    pagar(&pool, sin_dep.0, Some("880"), Some("2020-01-01")).await;
    let id = generar(&e, 10, "primera").await["id"].as_u64().unwrap();

    let (estado, cuerpo) = cerrar(&e, id).await;
    assert_eq!(estado, StatusCode::CONFLICT, "{cuerpo}");
    assert_eq!(cuerpo["error"], "faltan_datos");
    assert_eq!(cuerpo["detalle"]["sin_salario"][0]["id"], sin_salario.0);
    assert_eq!(cuerpo["detalle"]["sin_departamento"][0]["id"], sin_dep.0);
    assert_eq!(cuerpo["detalle"]["con_bonos_sin_recibo"], json!([]));
    let (estado_guardado,): (String,) =
        sqlx::query_as("SELECT estado FROM planillas WHERE id = ?").bind(id).fetch_one(&pool).await.unwrap();
    assert_eq!(estado_guardado, "borrador");
}

#[sqlx::test]
async fn departamento_sin_horario_bloquea_el_cierre(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let vacio = comun::solicitudes::departamento(&pool, "Sin horario", None, 5, 5).await;
    let persona = persona_con_sesion(&pool, &e.app, "vacio@empresa.com", Rol::Colaborador, Some(vacio)).await;
    pagar(&pool, persona.0, Some("880"), Some("2020-01-01")).await;
    sqlx::query("DELETE FROM horarios_base WHERE departamento_id = ?").bind(vacio).execute(&pool).await.unwrap();
    let id = generar(&e, 10, "primera").await["id"].as_u64().unwrap();

    let (estado, cuerpo) = cerrar(&e, id).await;
    assert_eq!(estado, StatusCode::CONFLICT, "{cuerpo}");
    assert_eq!(cuerpo["error"], "faltan_datos");
    assert_eq!(cuerpo["detalle"]["sin_departamento"][0]["id"], persona.0);
}

#[sqlx::test]
async fn bono_de_quien_ya_no_tiene_recibo_bloquea_el_cierre(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let id = generar(&e, 10, "primera").await["id"].as_u64().unwrap();
    let (estado, _) = bono(&e, id, e.colaborador.0, "Productividad", "50.00").await;
    assert_eq!(estado, StatusCode::CREATED);
    sqlx::query("UPDATE usuarios SET activo = FALSE WHERE id = ?").bind(e.colaborador.0).execute(&pool).await.unwrap();

    let (estado, cuerpo) = cerrar(&e, id).await;
    assert_eq!(estado, StatusCode::CONFLICT, "{cuerpo}");
    assert_eq!(cuerpo["error"], "faltan_datos");
    assert_eq!(cuerpo["detalle"]["con_bonos_sin_recibo"][0]["id"], e.colaborador.0);
}

#[sqlx::test]
async fn bono_tras_cerrar_409(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let id = generar(&e, 10, "primera").await["id"].as_u64().unwrap();
    let (_, creado) = bono(&e, id, e.colaborador.0, "Productividad", "50.00").await;
    let bono_id = creado["bonos"][0]["id"].as_u64().unwrap();
    let (estado, _) = cerrar(&e, id).await;
    assert_eq!(estado, StatusCode::OK);

    let (estado, cuerpo) = bono(&e, id, e.colaborador.0, "Otro", "10.00").await;
    assert_eq!((estado, cuerpo["error"].as_str()), (StatusCode::CONFLICT, Some("planilla_cerrada")));
    let ruta = format!("/api/planillas/{id}/bonos/{bono_id}");
    let (estado, _, cuerpo) =
        pedir(&e.app, "PUT", &ruta, Some(&e.rrhh.1), Some(json!({"concepto": "Meta", "monto": "75.00"}))).await;
    assert_eq!((estado, cuerpo["error"].as_str()), (StatusCode::CONFLICT, Some("planilla_cerrada")));
    let (estado, _, cuerpo) = pedir(&e.app, "DELETE", &ruta, Some(&e.rrhh.1), None).await;
    assert_eq!((estado, cuerpo["error"].as_str()), (StatusCode::CONFLICT, Some("planilla_cerrada")));
}

#[sqlx::test]
async fn recalcular_y_cerrar_de_nuevo_cerrada_409(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let id = generar_y_cerrar(&e, "primera").await;
    let (estado, cuerpo) = recalcular(&e.app, &e.rrhh.1, id).await;
    assert_eq!((estado, cuerpo["error"].as_str()), (StatusCode::CONFLICT, Some("planilla_cerrada")));
    let (estado, cuerpo) = cerrar(&e, id).await;
    assert_eq!((estado, cuerpo["error"].as_str()), (StatusCode::CONFLICT, Some("planilla_cerrada")));
}

#[sqlx::test]
async fn dos_cierres_a_la_vez_solo_uno(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let id = generar(&e, 10, "primera").await["id"].as_u64().unwrap();
    let ((estado_a, cuerpo_a), (estado_b, cuerpo_b)) = tokio::join!(cerrar(&e, id), cerrar(&e, id));
    let mut estados = [estado_a, estado_b];
    estados.sort();
    assert_eq!(estados, [StatusCode::OK, StatusCode::CONFLICT], "{cuerpo_a} {cuerpo_b}");
    let perdedor = if estado_a == StatusCode::CONFLICT { &cuerpo_a } else { &cuerpo_b };
    assert_eq!(perdedor["error"], "planilla_cerrada");
    let (cerradas,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM auditoria WHERE accion = 'planilla_cerrada'")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(cerradas, 1);
}

#[sqlx::test]
async fn tras_cerrar_se_genera_la_siguiente(pool: MySqlPool) {
    let e = escenario(&pool).await;
    generar_y_cerrar(&e, "primera").await;
    let segunda = generar(&e, 10, "segunda").await;
    assert_eq!(segunda["etiqueta"], "16–31 oct 2026");
    assert_eq!(segunda["estado"], "borrador");
}

/// Verifica que el resumen no tenga ajustes de ningún signo.
fn sin_ajustes(resumen: &Value) {
    assert_eq!(concepto(resumen, "ajuste_ingreso"), None, "{resumen}");
    assert_eq!(concepto(resumen, "ajuste_descuento"), None, "{resumen}");
}

#[sqlx::test]
async fn tardio_ausencia_se_descuenta_en_la_siguiente(pool: MySqlPool) {
    let e = escenario(&pool).await;
    generar_y_cerrar(&e, "primera").await;
    let ausencia = insertar_ausencia_con_estado(&pool, e.colaborador.0, e.dep, octubre(9), "injustificada").await;

    let segunda = generar(&e, 10, "segunda").await;
    let id = segunda["id"].as_u64().unwrap();
    let resumen = recibo_de(&segunda, e.colaborador.0);
    assert_eq!(concepto(resumen, "ajuste_descuento"), Some(d("40")));
    assert_eq!(decimal(&resumen["total_descuentos"]), d("40"));
    assert_eq!(decimal(&resumen["total_ingresos"]), d("440"));
    sin_ajustes(recibo_de(&segunda, e.supervisor.0));

    let recibo = recibo_completo(&e, id, e.colaborador.0).await;
    let ajuste = linea(&recibo, "ajuste");
    assert_eq!(ajuste["concepto"], "Ajuste de quincena anterior (1–15 oct 2026): Ausencia injustificada");
    assert_eq!(ajuste["tipo"], "descuento");
    assert_eq!(ajuste["quincena_origen"], "1–15 oct 2026");
    assert_eq!(ajuste["origenes"]["cantidad_registros"], 1);
    let origen = &ajuste["origenes"]["registros"][0];
    assert_eq!(
        (origen["tipo_registro"].as_str(), origen["registro_id"].as_u64()),
        (Some("incidencia"), Some(ausencia))
    );
    assert_eq!((origen["fecha"].as_str(), origen["con_efecto"].as_bool()), (Some("2026-10-09"), Some(true)));
}

#[sqlx::test]
async fn tardio_horas_extra_se_paga_en_la_siguiente(pool: MySqlPool) {
    let e = escenario(&pool).await;
    generar_y_cerrar(&e, "primera").await;
    insertar_horas_extra(&pool, e.colaborador.0, e.dep, "confirmada", &[(octubre(12), "2", "1.5")]).await;

    let segunda = generar(&e, 10, "segunda").await;
    let resumen = recibo_de(&segunda, e.colaborador.0);
    assert_eq!(concepto(resumen, "ajuste_ingreso"), Some(d("15"))); // 2 × 1.5 × 5
    assert_eq!(decimal(&resumen["total_ingresos"]), d("455"));
    let recibo = recibo_completo(&e, segunda["id"].as_u64().unwrap(), e.colaborador.0).await;
    let ajuste = linea(&recibo, "ajuste");
    assert_eq!(ajuste["tipo"], "ingreso");
    assert_eq!(ajuste["concepto"], "Ajuste de quincena anterior (1–15 oct 2026): Horas extra");
    assert_eq!(ajuste["origenes"]["registros"][0]["tipo_registro"], "tramo_horas_extra");
}

#[sqlx::test]
async fn tardio_vacaciones_sin_efecto_en_dinero(pool: MySqlPool) {
    let e = escenario(&pool).await;
    generar_y_cerrar(&e, "primera").await;
    insertar_vacaciones(&pool, e.colaborador.0, e.dep, "aprobada", octubre(5), octubre(7)).await;

    let segunda = generar(&e, 10, "segunda").await;
    let resumen = recibo_de(&segunda, e.colaborador.0);
    assert_eq!(decimal(&resumen["total_ingresos"]), d("440"));
    assert_eq!(decimal(&resumen["total_descuentos"]), d("0"));
    assert_eq!(concepto(resumen, "ajuste_ingreso"), Some(d("0.00")));
    let recibo = recibo_completo(&e, segunda["id"].as_u64().unwrap(), e.colaborador.0).await;
    let ajuste = linea(&recibo, "ajuste");
    assert_eq!(decimal(&ajuste["monto"]), d("0"));
    assert_eq!(ajuste["origenes"]["cantidad_registros"], 3);
    assert!(ajuste["origenes"]["registros"].as_array().unwrap().iter().all(|o| o["con_efecto"] == false));

    // Tampoco reaparece en la tercera quincena.
    let (estado, _) = cerrar(&e, segunda["id"].as_u64().unwrap()).await;
    assert_eq!(estado, StatusCode::OK);
    let tercera = generar(&e, 11, "primera").await;
    sin_ajustes(recibo_de(&tercera, e.colaborador.0));
}

#[sqlx::test]
async fn tardio_horas_extra_y_ausencia_se_compensan_con_signo(pool: MySqlPool) {
    let e = escenario(&pool).await;
    generar_y_cerrar(&e, "primera").await;
    insertar_horas_extra(&pool, e.colaborador.0, e.dep, "confirmada", &[(octubre(12), "2", "1.5")]).await; // +15
    insertar_ausencia_con_estado(&pool, e.colaborador.0, e.dep, octubre(9), "injustificada").await; // −40

    let segunda = generar(&e, 10, "segunda").await;
    let resumen = recibo_de(&segunda, e.colaborador.0);
    // Nunca se compensan: las horas extra van completas como ingreso y la ausencia completa como descuento.
    assert_eq!(concepto(resumen, "ajuste_ingreso"), Some(d("15")));
    assert_eq!(concepto(resumen, "ajuste_descuento"), Some(d("40")));
    assert_eq!(resumen["conceptos"].get("ajuste"), None);
    assert_eq!(decimal(&resumen["total_ingresos"]), d("455"));
    assert_eq!(decimal(&resumen["total_descuentos"]), d("40"));
    // Neto = 440 + 15 − 40 (base gravable 415) menos las deducciones de ley sobre esa base.
    let deducciones: Decimal = ["css", "seguro_educativo", "isr"].iter().filter_map(|c| concepto(resumen, c)).sum();
    assert!(deducciones > Decimal::ZERO);
    assert_eq!(decimal(&resumen["neto"]), d("415") - deducciones);
}

#[sqlx::test]
async fn tardio_no_se_cobra_dos_veces(pool: MySqlPool) {
    let e = escenario(&pool).await;
    generar_y_cerrar(&e, "primera").await;
    insertar_ausencia_con_estado(&pool, e.colaborador.0, e.dep, octubre(9), "injustificada").await;
    let segunda = generar(&e, 10, "segunda").await;
    let id = segunda["id"].as_u64().unwrap();
    assert_eq!(concepto(recibo_de(&segunda, e.colaborador.0), "ajuste_descuento"), Some(d("40")));

    // Recalcular el borrador no lo duplica.
    let (_, recalculada) = recalcular(&e.app, &e.rrhh.1, id).await;
    assert_eq!(concepto(recibo_de(&recalculada, e.colaborador.0), "ajuste_descuento"), Some(d("40")));

    let (estado, _) = cerrar(&e, id).await;
    assert_eq!(estado, StatusCode::OK);
    let tercera = generar(&e, 11, "primera").await;
    sin_ajustes(recibo_de(&tercera, e.colaborador.0));
    assert_eq!(decimal(&recibo_de(&tercera, e.colaborador.0)["total_descuentos"]), d("0"));
}

#[sqlx::test]
async fn antes_de_la_primera_quincena_no_cuenta(pool: MySqlPool) {
    let e = escenario(&pool).await;
    insertar_ausencia_con_estado(&pool, e.colaborador.0, e.dep, octubre(9), "injustificada").await;
    let primera = generar(&e, 10, "segunda").await; // la primera quincena de la app
    sin_ajustes(recibo_de(&primera, e.colaborador.0));
    let (estado, _) = cerrar(&e, primera["id"].as_u64().unwrap()).await;
    assert_eq!(estado, StatusCode::OK);
    let siguiente = generar(&e, 11, "primera").await;
    sin_ajustes(recibo_de(&siguiente, e.colaborador.0));
}

#[sqlx::test]
async fn cada_ajuste_lleva_solo_sus_origenes(pool: MySqlPool) {
    let e = escenario(&pool).await;
    generar_y_cerrar(&e, "primera").await;
    insertar_ausencia_con_estado(&pool, e.colaborador.0, e.dep, octubre(8), "injustificada").await;
    insertar_ausencia_con_estado(&pool, e.colaborador.0, e.dep, octubre(9), "injustificada").await;
    insertar_horas_extra(&pool, e.colaborador.0, e.dep, "confirmada", &[(octubre(12), "2", "1.5")]).await;

    let segunda = generar(&e, 10, "segunda").await;
    let id = segunda["id"].as_u64().unwrap();
    let recibo = recibo_completo(&e, id, e.colaborador.0).await;
    let ajustes: Vec<&Value> = recibo["lineas"].as_array().unwrap().iter().filter(|l| l["clase"] == "ajuste").collect();
    assert_eq!(ajustes.len(), 2, "{recibo}");
    let de = |texto: &str| ajustes.iter().find(|l| l["concepto"].as_str().unwrap().ends_with(texto)).copied().unwrap();
    assert_eq!(de("Ausencia injustificada")["origenes"]["cantidad_registros"], 2);
    assert_eq!(de("Horas extra")["origenes"]["cantidad_registros"], 1);
    assert_eq!(decimal(&recibo["total_descuentos"]), d("80"));
    assert_eq!(decimal(&recibo["total_ingresos"]), d("455"));

    // Lo mismo después de recalcular.
    recalcular(&e.app, &e.rrhh.1, id).await;
    let recibo = recibo_completo(&e, id, e.colaborador.0).await;
    let ajustes: Vec<&Value> = recibo["lineas"].as_array().unwrap().iter().filter(|l| l["clase"] == "ajuste").collect();
    assert_eq!(ajustes.len(), 2);
}

#[sqlx::test]
async fn parametros_leer_guardar_y_validar(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let (estado, parametros) = leer(&e.app, &e.rrhh.1, "/api/catalogos/planilla").await;
    assert_eq!(estado, StatusCode::OK, "{parametros}");
    assert_eq!(decimal(&parametros["porcentaje_css"]), d("0.0975"));
    assert_eq!(parametros["empresa_nombre"], "Gestio Libre S.A.");

    let mut nuevos = parametros.clone();
    nuevos["porcentaje_css"] = json!("0.1");
    nuevos["empresa_ruc"] = json!("123-456-789");
    let (estado, _, guardados) = pedir(&e.app, "PUT", "/api/catalogos/planilla", Some(&e.rrhh.1), Some(nuevos)).await;
    assert_eq!(estado, StatusCode::OK, "{guardados}");
    assert_eq!(decimal(&guardados["porcentaje_css"]), d("0.1"));
    let (_, leidos) = leer(&e.app, &e.rrhh.1, "/api/catalogos/planilla").await;
    assert_eq!(leidos["empresa_ruc"], "123-456-789");
    // La planilla usa los parámetros guardados: 10 % de 440.
    let borrador = generar(&e, 10, "primera").await;
    assert_eq!(concepto(recibo_de(&borrador, e.colaborador.0), "css"), Some(d("44")));

    let mut invalidos = leidos.clone();
    invalidos["porcentaje_css"] = json!("1.5");
    let (estado, _, cuerpo) = pedir(&e.app, "PUT", "/api/catalogos/planilla", Some(&e.rrhh.1), Some(invalidos)).await;
    assert_eq!(estado, StatusCode::BAD_REQUEST);
    assert_eq!(cuerpo["error"], "configuracion_invalida");
    let (_, igual) = leer(&e.app, &e.rrhh.1, "/api/catalogos/planilla").await;
    assert_eq!(igual, leidos, "un PUT inválido no cambia nada");
}

#[sqlx::test]
async fn parametros_solo_rrhh(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let gerencia = persona_con_sesion(&pool, &e.app, "ger@empresa.com", Rol::Gerencia, Some(e.dep)).await;
    let admin = persona_con_sesion(&pool, &e.app, "adm@empresa.com", Rol::Admin, None).await;
    let (_, parametros) = leer(&e.app, &e.rrhh.1, "/api/catalogos/planilla").await;
    for cookie in [&e.colaborador.1, &e.supervisor.1, &gerencia.1, &admin.1] {
        let (estado, _) = leer(&e.app, cookie, "/api/catalogos/planilla").await;
        assert_eq!(estado, StatusCode::FORBIDDEN);
        let (estado, _, _) =
            pedir(&e.app, "PUT", "/api/catalogos/planilla", Some(cookie), Some(parametros.clone())).await;
        assert_eq!(estado, StatusCode::FORBIDDEN);
    }
    let (estado, _, _) = pedir(&e.app, "GET", "/api/catalogos/planilla", None, None).await;
    assert_eq!(estado, StatusCode::UNAUTHORIZED);
}

#[sqlx::test]
async fn bonos_y_cierre_solo_rrhh(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let id = generar(&e, 10, "primera").await["id"].as_u64().unwrap();
    let cuerpo = json!({"persona_id": e.colaborador.0, "concepto": "Bono", "monto": "10.00"});
    for cookie in [&e.colaborador.1, &e.supervisor.1] {
        let (estado, _, _) =
            pedir(&e.app, "POST", &format!("/api/planillas/{id}/bonos"), Some(cookie), Some(cuerpo.clone())).await;
        assert_eq!(estado, StatusCode::FORBIDDEN);
        let (estado, _, _) = pedir(&e.app, "POST", &format!("/api/planillas/{id}/cerrar"), Some(cookie), None).await;
        assert_eq!(estado, StatusCode::FORBIDDEN);
    }
    let (estado, _, _) = pedir(&e.app, "POST", &format!("/api/planillas/{id}/cerrar"), None, None).await;
    assert_eq!(estado, StatusCode::UNAUTHORIZED);
}

#[sqlx::test]
async fn cierre_y_bonos_se_auditan(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let id = generar(&e, 10, "primera").await["id"].as_u64().unwrap();
    let (_, creado) = bono(&e, id, e.colaborador.0, "Productividad", "50.00").await;
    let bono_id = creado["bonos"][0]["id"].as_u64().unwrap();
    let (nuevo, actor) = ultimo_evento(&pool, "bono_creado").await;
    assert_eq!(actor, Some(e.rrhh.0));
    assert_eq!(nuevo.expect("valor nuevo")["concepto"], "Productividad");

    let ruta = format!("/api/planillas/{id}/bonos/{bono_id}");
    pedir(&e.app, "PUT", &ruta, Some(&e.rrhh.1), Some(json!({"concepto": "Meta", "monto": "75.00"}))).await;
    let (nuevo, _) = ultimo_evento(&pool, "bono_editado").await;
    assert_eq!(nuevo.expect("valor nuevo")["concepto"], "Meta");
    let (anterior,): (Option<String>,) = sqlx::query_as(
        "SELECT CAST(valor_anterior AS CHAR) FROM auditoria WHERE accion = 'bono_editado' ORDER BY id DESC LIMIT 1",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(anterior.expect("valor anterior").contains("Productividad"));

    pedir(&e.app, "DELETE", &ruta, Some(&e.rrhh.1), None).await;
    let (_, actor) = ultimo_evento(&pool, "bono_quitado").await;
    assert_eq!(actor, Some(e.rrhh.0));

    let (estado, _) = cerrar(&e, id).await;
    assert_eq!(estado, StatusCode::OK);
    let (nuevo, actor) = ultimo_evento(&pool, "planilla_cerrada").await;
    assert_eq!(actor, Some(e.rrhh.0));
    assert_eq!(nuevo.expect("valor nuevo")["inicio"], "2026-10-01");

    let (_, parametros) = leer(&e.app, &e.rrhh.1, "/api/catalogos/planilla").await;
    let mut nuevos = parametros.clone();
    nuevos["porcentaje_css"] = json!("0.1");
    pedir(&e.app, "PUT", "/api/catalogos/planilla", Some(&e.rrhh.1), Some(nuevos)).await;
    let (nuevo, actor) = ultimo_evento(&pool, "parametros_planilla_cambiados").await;
    assert_eq!(actor, Some(e.rrhh.0));
    assert_eq!(decimal(&nuevo.expect("valor nuevo")["porcentaje_css"]), d("0.1"));
}

#[sqlx::test]
async fn permiso_con_goce_atendido_a_tiempo_no_sale_como_tardio(pool: MySqlPool) {
    let e = escenario(&pool).await;
    insertar_permiso_de_dia(&pool, e.colaborador.0, e.dep, "aprobada", true, octubre(8), octubre(8)).await;
    insertar_vacaciones(&pool, e.colaborador.0, e.dep, "aprobada", octubre(5), octubre(5)).await;
    generar_y_cerrar(&e, "primera").await;
    let segunda = generar(&e, 10, "segunda").await;
    sin_ajustes(recibo_de(&segunda, e.colaborador.0));
}

#[sqlx::test]
async fn tardio_permiso_sin_goce_dias_se_descuenta(pool: MySqlPool) {
    let e = escenario(&pool).await;
    generar_y_cerrar(&e, "primera").await;
    insertar_permiso_de_dia(&pool, e.colaborador.0, e.dep, "aprobada", false, octubre(8), octubre(9)).await;

    let segunda = generar(&e, 10, "segunda").await;
    let resumen = recibo_de(&segunda, e.colaborador.0);
    assert_eq!(concepto(resumen, "ajuste_descuento"), Some(d("80"))); // 2 días × 40
    assert_eq!(decimal(&resumen["total_descuentos"]), d("80"));
    let recibo = recibo_completo(&e, segunda["id"].as_u64().unwrap(), e.colaborador.0).await;
    let ajuste = linea(&recibo, "ajuste");
    assert_eq!(ajuste["concepto"], "Ajuste de quincena anterior (1–15 oct 2026): Permiso sin goce (días)");
    assert_eq!(ajuste["tipo"], "descuento");
    assert_eq!(ajuste["origenes"]["cantidad_registros"], 2);
    assert!(ajuste["origenes"]["registros"].as_array().unwrap().iter().all(|o| o["con_efecto"] == true));
}

#[sqlx::test]
async fn tardio_permiso_sin_goce_horas_se_descuenta(pool: MySqlPool) {
    let e = escenario(&pool).await;
    generar_y_cerrar(&e, "primera").await;
    insertar_permiso_horas_sin_goce(&pool, e.colaborador.0, e.dep, octubre(8), "09:00", "11:00").await;

    let segunda = generar(&e, 10, "segunda").await;
    let resumen = recibo_de(&segunda, e.colaborador.0);
    assert_eq!(concepto(resumen, "ajuste_descuento"), Some(d("10"))); // 2 horas × 5
    assert_eq!(decimal(&resumen["total_descuentos"]), d("10"));
    let recibo = recibo_completo(&e, segunda["id"].as_u64().unwrap(), e.colaborador.0).await;
    let ajuste = linea(&recibo, "ajuste");
    assert_eq!(ajuste["concepto"], "Ajuste de quincena anterior (1–15 oct 2026): Permiso sin goce (horas)");
    assert_eq!(ajuste["tipo"], "descuento");
    assert_eq!(ajuste["origenes"]["registros"][0]["con_efecto"], true);
}

#[sqlx::test]
async fn tardio_tardanza_se_descuenta(pool: MySqlPool) {
    let e = escenario(&pool).await;
    generar_y_cerrar(&e, "primera").await;
    insertar_tardanza(&pool, e.colaborador.0, e.dep, octubre(8), 30, "injustificada").await;

    let segunda = generar(&e, 10, "segunda").await;
    let resumen = recibo_de(&segunda, e.colaborador.0);
    assert_eq!(concepto(resumen, "ajuste_descuento"), Some(d("2.50"))); // media hora × 5
    assert_eq!(decimal(&resumen["total_descuentos"]), d("2.50"));
    let recibo = recibo_completo(&e, segunda["id"].as_u64().unwrap(), e.colaborador.0).await;
    let ajuste = linea(&recibo, "ajuste");
    assert_eq!(ajuste["concepto"], "Ajuste de quincena anterior (1–15 oct 2026): Tardanza injustificada");
    assert_eq!(ajuste["tipo"], "descuento");
    assert_eq!(ajuste["origenes"]["registros"][0]["tipo_registro"], "incidencia");
}

#[sqlx::test]
async fn tardio_permiso_con_goce_sin_efecto(pool: MySqlPool) {
    let e = escenario(&pool).await;
    generar_y_cerrar(&e, "primera").await;
    insertar_permiso_de_dia(&pool, e.colaborador.0, e.dep, "aprobada", true, octubre(8), octubre(8)).await;

    let segunda = generar(&e, 10, "segunda").await;
    let resumen = recibo_de(&segunda, e.colaborador.0);
    assert_eq!(concepto(resumen, "ajuste_ingreso"), Some(d("0.00")));
    assert_eq!(decimal(&resumen["total_ingresos"]), d("440"));
    assert_eq!(decimal(&resumen["total_descuentos"]), d("0"));
    let recibo = recibo_completo(&e, segunda["id"].as_u64().unwrap(), e.colaborador.0).await;
    let ajuste = linea(&recibo, "ajuste");
    assert_eq!(ajuste["monto"], "0.00");
    assert!(ajuste["concepto"].as_str().unwrap().ends_with("(sin efecto en el pago)"));
    assert_eq!(ajuste["origenes"]["cantidad_registros"], 1);
    assert!(ajuste["origenes"]["registros"].as_array().unwrap().iter().all(|o| o["con_efecto"] == false));
}

#[sqlx::test]
async fn permiso_sin_goce_horas_entre_dos_quincenas(pool: MySqlPool) {
    let e = escenario(&pool).await;
    // Martes 13 a lunes 19: 13, 14 y 15 caen en la primera quincena; 16 y 19 en la segunda (17 y 18 son fin de semana).
    insertar_permiso_horas_sin_goce_entre(&pool, e.colaborador.0, e.dep, (octubre(13), octubre(19)), "09:00", "11:00").await;

    let primera = generar(&e, 10, "primera").await;
    assert_eq!(concepto(recibo_de(&primera, e.colaborador.0), "permiso_horas"), Some(d("30"))); // 3 días × 2 h × 5
    let (estado, cuerpo) = cerrar(&e, primera["id"].as_u64().unwrap()).await;
    assert_eq!(estado, StatusCode::OK, "{cuerpo}");
    let segunda = generar(&e, 10, "segunda").await;
    assert_eq!(concepto(recibo_de(&segunda, e.colaborador.0), "permiso_horas"), Some(d("20"))); // 2 días × 2 h × 5
    assert_eq!(concepto(recibo_de(&segunda, e.colaborador.0), "ajuste_descuento"), None, "nada llega tarde");
}

#[sqlx::test]
async fn permiso_sin_horas_ya_atendido_no_advierte_en_la_planilla_siguiente(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let permiso = insertar_permiso_horas_sin_goce(&pool, e.colaborador.0, e.dep, octubre(13), "09:00", "11:00").await;
    generar_y_cerrar(&e, "primera").await; // el descuento del 13 queda atendido por esta planilla
    sqlx::query("UPDATE solicitudes SET hora_inicio = NULL, hora_fin = NULL WHERE id = ?")
        .bind(permiso)
        .execute(&pool)
        .await
        .unwrap();

    // Ya no hay nada por aplicar de ese permiso: el ajuste tardío no debe avisar de horas faltantes.
    let segunda = generar(&e, 10, "segunda").await;
    let advertencias = recibo_de(&segunda, e.colaborador.0)["advertencias"].as_array().unwrap().clone();
    assert!(advertencias.is_empty(), "{advertencias:?}");
}
