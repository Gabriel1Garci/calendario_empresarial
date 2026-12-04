//! Pruebas de la API del XIII mes (rebanada 6, tarea 4). Patrón: pruebas de integración contra MariaDB real con la
//! partida 2 de 2026 (16-abr a 15-ago), ya pasada; sus 8 quincenas se generan y cierran por la API. Con salario 880 una
//! quincena completa devenga 440, así que 8 quincenas dan 3520 y el XIII es 293.33.

mod comun;

use axum::http::StatusCode;
use gestio_api::roles::Rol;
use serde_json::{Value, json};
use sqlx::MySqlPool;

use comun::pedir;
use comun::planilla::{
    Escenario, concepto, d, decimal, escenario, generar_quincena, insertar_ausencia_con_estado, insertar_horas_extra,
    leer, pagar, recalcular, recibo_de,
};
use comun::solicitudes::{persona_con_sesion, ultimo_evento};

/// Las 8 quincenas de la partida 2 de 2026: (mes, mitad).
const QUINCENAS: [(u32, &str); 8] = [
    (4, "segunda"),
    (5, "primera"),
    (5, "segunda"),
    (6, "primera"),
    (6, "segunda"),
    (7, "primera"),
    (7, "segunda"),
    (8, "primera"),
];

/// Pide cerrar una planilla.
async fn cerrar(e: &Escenario, id: u64) -> (StatusCode, Value) {
    let (estado, _, json) = pedir(&e.app, "POST", &format!("/api/planillas/{id}/cerrar"), Some(&e.rrhh.1), None).await;
    (estado, json)
}

/// Genera una quincena de 2026 por la API (debe salir bien) y devuelve su id.
async fn generar_q(e: &Escenario, (mes, mitad): (u32, &str)) -> u64 {
    let (estado, detalle) = generar_quincena(&e.app, &e.rrhh.1, 2026, mes, mitad).await;
    assert_eq!(estado, StatusCode::CREATED, "{detalle}");
    detalle["id"].as_u64().unwrap()
}

/// Genera y cierra las quincenas dadas, en orden.
async fn cerrar_quincenas(e: &Escenario, quincenas: &[(u32, &str)]) {
    for quincena in quincenas {
        let id = generar_q(e, *quincena).await;
        let (estado, cuerpo) = cerrar(e, id).await;
        assert_eq!(estado, StatusCode::OK, "{cuerpo}");
    }
}

/// Genera el XIII por la API.
async fn generar_decimo(e: &Escenario, anio: i32, partida: i32) -> (StatusCode, Value) {
    let (estado, _, json) = pedir(
        &e.app,
        "POST",
        "/api/planillas/decimo",
        Some(&e.rrhh.1),
        Some(json!({"anio": anio, "partida": partida})),
    )
    .await;
    (estado, json)
}

/// Genera la partida 2 de 2026 (debe salir bien).
async fn decimo_2_de_2026(e: &Escenario) -> Value {
    let (estado, detalle) = generar_decimo(e, 2026, 2).await;
    assert_eq!(estado, StatusCode::CREATED, "{detalle}");
    detalle
}

/// `Recibo` completo de una persona en una planilla.
async fn recibo_completo(e: &Escenario, planilla: u64, persona: u64) -> Value {
    let (estado, recibo) = leer(&e.app, &e.rrhh.1, &format!("/api/planillas/{planilla}/recibos/{persona}")).await;
    assert_eq!(estado, StatusCode::OK, "{recibo}");
    recibo
}

/// Línea de una clase de un `Recibo`.
fn linea<'a>(recibo: &'a Value, clase: &str) -> &'a Value {
    recibo["lineas"]
        .as_array()
        .unwrap()
        .iter()
        .find(|l| l["clase"] == clase)
        .unwrap_or_else(|| panic!("sin línea {clase}"))
}

/// Cuántas quincenas del detalle de la línea XIII son estimadas.
fn estimadas(recibo: &Value) -> Vec<bool> {
    linea(recibo, "decimo")["detalle"].as_array().unwrap().iter().map(|q| q["estimado"].as_bool().unwrap()).collect()
}

#[sqlx::test]
async fn decimo_con_quincenas_cerradas(pool: MySqlPool) {
    let e = escenario(&pool).await;
    cerrar_quincenas(&e, &QUINCENAS).await;
    let detalle = decimo_2_de_2026(&e).await;
    assert_eq!(detalle["tipo"], "decimo");
    assert_eq!(detalle["etiqueta"], "XIII mes – 2.ª partida 2026");
    assert_eq!((detalle["inicio"].as_str(), detalle["fin"].as_str()), (Some("2026-04-16"), Some("2026-08-15")));
    assert_eq!(detalle["estado"], "borrador");
    assert_eq!(detalle["avisos"]["quincenas_sin_cerrar"], json!([]));

    let resumen = recibo_de(&detalle, e.colaborador.0);
    assert_eq!(concepto(resumen, "decimo"), Some(d("293.33"))); // 8 × 440 / 12
    assert_eq!(concepto(resumen, "css"), Some(d("21.27"))); // 7.25 %
    assert_eq!(concepto(resumen, "isr"), None);
    assert_eq!(decimal(&resumen["neto"]), d("272.06"));
    assert_eq!(decimal(&detalle["totales"]["ingresos"]), d("879.99")); // 3 personas × 293.33

    let recibo = recibo_completo(&e, detalle["id"].as_u64().unwrap(), e.colaborador.0).await;
    let linea = linea(&recibo, "decimo");
    assert_eq!(linea["cantidad"], "3520.00"); // total devengado con 2 decimales: la web lo muestra como base
    assert_eq!(linea["detalle"].as_array().unwrap().len(), 8);
    assert_eq!(linea["detalle"][0]["quincena"], "16–30 abr 2026");
    assert_eq!(estimadas(&recibo), vec![false; 8]);
    assert_eq!(linea["detalle"][0]["monto"], "440.00");
    assert_eq!(linea["origenes"]["cantidad_registros"], 0);
}

#[sqlx::test]
async fn decimo_estima_antes_de_la_app(pool: MySqlPool) {
    let e = escenario(&pool).await;
    // Ingresa el miércoles 6 de mayo: abril 0, mayo 1.ª 8 de 11 días laborables (320), el resto completo.
    pagar(&pool, e.colaborador.0, Some("880"), Some("2026-05-06")).await;
    cerrar_quincenas(&e, &QUINCENAS[3..]).await; // la app empieza el 1 de junio
    let detalle = decimo_2_de_2026(&e).await;

    let supervisor = recibo_completo(&e, detalle["id"].as_u64().unwrap(), e.supervisor.0).await;
    assert_eq!(estimadas(&supervisor), vec![true, true, true, false, false, false, false, false]);
    assert_eq!(decimal(&supervisor["total_ingresos"]), d("293.33"));

    let colaborador = recibo_completo(&e, detalle["id"].as_u64().unwrap(), e.colaborador.0).await;
    let montos: Vec<_> =
        linea(&colaborador, "decimo")["detalle"].as_array().unwrap().iter().map(|q| decimal(&q["monto"])).collect();
    assert_eq!(&montos[..3], &[d("0"), d("320"), d("440")]);
    // Estimada, en cero y completa: todos los montos del detalle salen con 2 decimales.
    let textos: Vec<_> = linea(&colaborador, "decimo")["detalle"]
        .as_array()
        .unwrap()
        .iter()
        .map(|q| q["monto"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(&textos[..3], &["0.00", "320.00", "440.00"]);
    assert_eq!(linea(&colaborador, "decimo")["cantidad"], "2960.00");
    assert_eq!(decimal(&colaborador["total_ingresos"]), d("246.67")); // 2960 / 12
}

#[sqlx::test]
async fn decimo_con_estimadas_y_cerradas_se_cierra(pool: MySqlPool) {
    let e = escenario(&pool).await;
    pagar(&pool, e.colaborador.0, Some("880"), Some("2026-05-06")).await;
    cerrar_quincenas(&e, &QUINCENAS[3..]).await;
    let id = decimo_2_de_2026(&e).await["id"].as_u64().unwrap();
    let (estado, cerrado) = cerrar(&e, id).await;
    assert_eq!(estado, StatusCode::OK, "{cerrado}");
    assert_eq!(cerrado["estado"], "cerrada");
    assert_eq!(estimadas(&recibo_completo(&e, id, e.supervisor.0).await)[..3], [true, true, true]);
}

#[sqlx::test]
async fn decimo_sin_devengado_no_tiene_recibo(pool: MySqlPool) {
    let e = escenario(&pool).await;
    cerrar_quincenas(&e, &QUINCENAS[3..]).await;
    // Entra el 10 de agosto: no tiene recibos en las quincenas cerradas ni estimadas antes de ingresar.
    let nuevo = persona_con_sesion(&pool, &e.app, "nuevo@empresa.com", Rol::Colaborador, Some(e.dep)).await;
    pagar(&pool, nuevo.0, Some("880"), Some("2026-08-10")).await;
    let detalle = decimo_2_de_2026(&e).await;
    let personas: Vec<u64> =
        detalle["recibos"].as_array().unwrap().iter().map(|r| r["persona"]["id"].as_u64().unwrap()).collect();
    assert!(!personas.contains(&nuevo.0), "{personas:?}");
    assert!(personas.contains(&e.colaborador.0));
}

#[sqlx::test]
async fn decimo_incluye_horas_extra_bonos_y_ajustes(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let primera = generar_q(&e, QUINCENAS[0]).await;
    let cuerpo = json!({"persona_id": e.colaborador.0, "concepto": "Meta", "monto": "50.00"});
    let (estado, _, bono) =
        pedir(&e.app, "POST", &format!("/api/planillas/{primera}/bonos"), Some(&e.rrhh.1), Some(cuerpo)).await;
    assert_eq!(estado, StatusCode::CREATED, "{bono}");
    let abril = |dia| chrono::NaiveDate::from_ymd_opt(2026, 4, dia).unwrap();
    insertar_horas_extra(&pool, e.colaborador.0, e.dep, "confirmada", &[(abril(21), "2", "1.5")]).await; // +15
    let (estado, cuerpo) = cerrar(&e, primera).await;
    assert_eq!(estado, StatusCode::OK, "{cuerpo}");
    // Ausencia tardía de la primera quincena: se descuenta (40) en la siguiente.
    insertar_ausencia_con_estado(&pool, e.colaborador.0, e.dep, abril(20), "injustificada").await;
    cerrar_quincenas(&e, &QUINCENAS[1..]).await;

    let detalle = decimo_2_de_2026(&e).await;
    let recibo = recibo_completo(&e, detalle["id"].as_u64().unwrap(), e.colaborador.0).await;
    let montos: Vec<_> =
        linea(&recibo, "decimo")["detalle"].as_array().unwrap().iter().map(|q| decimal(&q["monto"])).collect();
    assert_eq!(montos[0], d("505")); // 440 + bono 50 + horas extra 15
    assert_eq!(montos[1], d("400")); // 440 − ajuste 40
    assert_eq!(decimal(&recibo["total_ingresos"]), d("295.42")); // 3545 / 12
}

#[sqlx::test]
async fn decimo_no_cierra_con_quincenas_abiertas(pool: MySqlPool) {
    let e = escenario(&pool).await;
    cerrar_quincenas(&e, &QUINCENAS[..3]).await;
    generar_q(&e, QUINCENAS[3]).await; // junio 1.ª queda en borrador
    let detalle = decimo_2_de_2026(&e).await;
    let sin_cerrar = detalle["avisos"]["quincenas_sin_cerrar"].as_array().unwrap();
    assert_eq!(sin_cerrar.len(), 5);
    assert_eq!(sin_cerrar[0], "1–15 jun 2026");
    assert_eq!(sin_cerrar[4], "1–15 ago 2026");
    assert_eq!(decimal(&recibo_de(&detalle, e.colaborador.0)["total_ingresos"]), d("110.00")); // 3 × 440 / 12

    let id = detalle["id"].as_u64().unwrap();
    let (estado, cuerpo) = cerrar(&e, id).await;
    assert_eq!(estado, StatusCode::CONFLICT, "{cuerpo}");
    assert_eq!(cuerpo["error"], "quincenas_sin_cerrar");
    let (_, igual) = leer(&e.app, &e.rrhh.1, &format!("/api/planillas/{id}")).await;
    assert_eq!(igual["estado"], "borrador");
}

#[sqlx::test]
async fn decimo_antes_del_fin_409(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let id = decimo_2_de_2026(&e).await["id"].as_u64().unwrap();
    sqlx::query("UPDATE planillas SET fin = DATE_ADD(CURDATE(), INTERVAL 5 DAY) WHERE id = ?")
        .bind(id)
        .execute(&pool)
        .await
        .unwrap();
    let (estado, cuerpo) = cerrar(&e, id).await;
    assert_eq!((estado, cuerpo["error"].as_str()), (StatusCode::CONFLICT, Some("aun_no_se_puede_cerrar")));
}

#[sqlx::test]
async fn decimo_cierra_y_queda_inmutable(pool: MySqlPool) {
    let e = escenario(&pool).await;
    cerrar_quincenas(&e, &QUINCENAS).await;
    let id = decimo_2_de_2026(&e).await["id"].as_u64().unwrap();
    let (estado, cerrado) = cerrar(&e, id).await;
    assert_eq!(estado, StatusCode::OK, "{cerrado}");
    assert_eq!(cerrado["estado"], "cerrada");
    let antes = recibo_completo(&e, id, e.colaborador.0).await;
    assert!(!antes["saldo_vacaciones"].is_null());
    assert_eq!(antes["empresa"]["nombre"], "Gestio Libre S.A.");
    let (nuevo, actor) = ultimo_evento(&pool, "planilla_cerrada").await;
    assert_eq!(
        (actor, nuevo.unwrap()["tipo"].as_str().map(String::from)),
        (Some(e.rrhh.0), Some("decimo".to_string()))
    );

    pagar(&pool, e.colaborador.0, Some("2000"), Some("2020-01-01")).await;
    let (estado, cuerpo) = recalcular(&e.app, &e.rrhh.1, id).await;
    assert_eq!((estado, cuerpo["error"].as_str()), (StatusCode::CONFLICT, Some("planilla_cerrada")));
    let (estado, cuerpo) = cerrar(&e, id).await;
    assert_eq!((estado, cuerpo["error"].as_str()), (StatusCode::CONFLICT, Some("planilla_cerrada")));
    assert_eq!(antes, recibo_completo(&e, id, e.colaborador.0).await);
    let (_, detalle) = leer(&e.app, &e.rrhh.1, &format!("/api/planillas/{id}")).await;
    assert_eq!(detalle["avisos"]["quincenas_sin_cerrar"], json!([]));
    let (estado, cuerpo) = generar_decimo(&e, 2026, 2).await;
    assert_eq!((estado, cuerpo["error"].as_str()), (StatusCode::CONFLICT, Some("ya_existe")));
}

#[sqlx::test]
async fn decimo_recalcula_y_se_audita(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let id = decimo_2_de_2026(&e).await["id"].as_u64().unwrap();
    let (nuevo, actor) = ultimo_evento(&pool, "planilla_generada").await;
    assert_eq!(
        (actor, nuevo.unwrap()["tipo"].as_str().map(String::from)),
        (Some(e.rrhh.0), Some("decimo".to_string()))
    );
    pagar(&pool, e.colaborador.0, Some("1760"), Some("2020-01-01")).await;
    let (estado, detalle) = recalcular(&e.app, &e.rrhh.1, id).await;
    assert_eq!(estado, StatusCode::OK, "{detalle}");
    assert_eq!(concepto(recibo_de(&detalle, e.colaborador.0), "decimo"), Some(d("586.67"))); // 8 × 880 / 12
    let (_, actor) = ultimo_evento(&pool, "planilla_recalculada").await;
    assert_eq!(actor, Some(e.rrhh.0));
}

#[sqlx::test]
async fn decimo_sin_salario_bloquea_el_cierre(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let sin_salario = persona_con_sesion(&pool, &e.app, "ss@empresa.com", Rol::Colaborador, Some(e.dep)).await;
    pagar(&pool, sin_salario.0, None, Some("2020-01-01")).await;
    let id = decimo_2_de_2026(&e).await["id"].as_u64().unwrap();
    let (estado, cuerpo) = cerrar(&e, id).await;
    assert_eq!(estado, StatusCode::CONFLICT, "{cuerpo}");
    assert_eq!(cuerpo["error"], "faltan_datos");
    assert_eq!(cuerpo["detalle"]["sin_salario"][0]["id"], sin_salario.0);
}

#[sqlx::test]
async fn decimo_no_admite_bonos(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let id = decimo_2_de_2026(&e).await["id"].as_u64().unwrap();
    let cuerpo = json!({"persona_id": e.colaborador.0, "concepto": "Bono", "monto": "10.00"});
    let (estado, _, respuesta) =
        pedir(&e.app, "POST", &format!("/api/planillas/{id}/bonos"), Some(&e.rrhh.1), Some(cuerpo)).await;
    assert_eq!((estado, respuesta["error"].as_str()), (StatusCode::CONFLICT, Some("no_admite_bonos")));
}

#[sqlx::test]
async fn decimo_futuro_400(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let (estado, cuerpo) = generar_decimo(&e, 2099, 1).await;
    assert_eq!((estado, cuerpo["error"].as_str()), (StatusCode::BAD_REQUEST, Some("partida_futura")));
    for partida in [0, 4, 300] {
        let (estado, cuerpo) = generar_decimo(&e, 2026, partida).await;
        assert_eq!(
            (estado, cuerpo["error"].as_str()),
            (StatusCode::BAD_REQUEST, Some("partida_invalida")),
            "{partida}"
        );
    }
    let (_, lista) = leer(&e.app, &e.rrhh.1, "/api/planillas?tipo=decimo").await;
    assert_eq!(lista, json!([]));
}

#[sqlx::test]
async fn decimo_solo_rrhh(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let gerencia = persona_con_sesion(&pool, &e.app, "ger@empresa.com", Rol::Gerencia, Some(e.dep)).await;
    let admin = persona_con_sesion(&pool, &e.app, "adm@empresa.com", Rol::Admin, None).await;
    for cookie in [&e.colaborador.1, &e.supervisor.1, &gerencia.1, &admin.1] {
        let (estado, _, _) =
            pedir(&e.app, "POST", "/api/planillas/decimo", Some(cookie), Some(json!({"anio": 2026, "partida": 2})))
                .await;
        assert_eq!(estado, StatusCode::FORBIDDEN);
    }
    let (estado, _, _) =
        pedir(&e.app, "POST", "/api/planillas/decimo", None, Some(json!({"anio": 2026, "partida": 2}))).await;
    assert_eq!(estado, StatusCode::UNAUTHORIZED);
}
