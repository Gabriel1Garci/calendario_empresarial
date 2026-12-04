//! Pruebas de Mis recibos (rebanada 6, tarea 4). Patrón: pruebas de integración contra MariaDB real con quincenas de
//! octubre y noviembre de 2026 generadas y cerradas por la API.

mod comun;

use axum::http::StatusCode;
use gestio_api::roles::Rol;
use serde_json::json;
use sqlx::MySqlPool;

use comun::pedir;
use comun::planilla::{Escenario, d, decimal, escenario, generar_quincena, leer};
use comun::solicitudes::persona_con_sesion;

/// Genera una quincena de 2026 y, si se pide, la cierra; devuelve su id.
async fn quincena(e: &Escenario, mes: u32, mitad: &str, cerrar: bool) -> u64 {
    let (estado, detalle) = generar_quincena(&e.app, &e.rrhh.1, 2026, mes, mitad).await;
    assert_eq!(estado, StatusCode::CREATED, "{detalle}");
    let id = detalle["id"].as_u64().unwrap();
    if cerrar {
        let (estado, _, cuerpo) =
            pedir(&e.app, "POST", &format!("/api/planillas/{id}/cerrar"), Some(&e.rrhh.1), None).await;
        assert_eq!(estado, StatusCode::OK, "{cuerpo}");
    }
    id
}

/// Id del recibo de una persona en una planilla.
async fn recibo_id(pool: &MySqlPool, planilla: u64, persona: u64) -> u64 {
    let (id,): (u64,) = sqlx::query_as("SELECT id FROM recibos WHERE planilla_id = ? AND persona_id = ?")
        .bind(planilla)
        .bind(persona)
        .fetch_one(pool)
        .await
        .unwrap();
    id
}

#[sqlx::test]
async fn mis_recibos_solo_cerrados_y_propios(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let primera = quincena(&e, 10, "primera", true).await;
    let segunda = quincena(&e, 10, "segunda", true).await;
    quincena(&e, 11, "primera", false).await; // borrador: no aparece

    let (estado, lista) = leer(&e.app, &e.colaborador.1, "/api/recibos/mios").await;
    assert_eq!(estado, StatusCode::OK, "{lista}");
    let filas = lista.as_array().unwrap();
    assert_eq!(filas.len(), 2);
    assert_eq!(filas[0]["id"], recibo_id(&pool, segunda, e.colaborador.0).await);
    assert_eq!(filas[1]["id"], recibo_id(&pool, primera, e.colaborador.0).await);
    assert_eq!(filas[0]["planilla"]["etiqueta"], "16–31 oct 2026");
    assert_eq!(filas[0]["planilla"]["tipo"], "quincena");
    assert_eq!(filas[0]["planilla"]["estado"], "cerrada");
    assert_eq!(filas[1]["planilla"]["inicio"], "2026-10-01");
    assert_eq!(decimal(&filas[0]["neto"]), d("389.06"));
    assert!(filas[0]["cerrada_en"].as_str().is_some_and(|texto| texto.starts_with("20")), "{lista}");

    // Supervisor y RRHH ven solo los suyos.
    for persona in [&e.supervisor, &e.rrhh] {
        let (estado, lista) = leer(&e.app, &persona.1, "/api/recibos/mios").await;
        assert_eq!(estado, StatusCode::OK);
        assert_eq!(lista.as_array().unwrap().len(), 2);
        assert_eq!(lista[0]["id"], recibo_id(&pool, segunda, persona.0).await);
    }
}

#[sqlx::test]
async fn recibo_propio_igual_al_de_rrhh(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let planilla = quincena(&e, 10, "primera", true).await;
    let id = recibo_id(&pool, planilla, e.colaborador.0).await;
    let (estado, recibo) = leer(&e.app, &e.colaborador.1, &format!("/api/recibos/{id}")).await;
    assert_eq!(estado, StatusCode::OK, "{recibo}");
    let (_, el_de_rrhh) =
        leer(&e.app, &e.rrhh.1, &format!("/api/planillas/{planilla}/recibos/{}", e.colaborador.0)).await;
    assert_eq!(recibo, el_de_rrhh);
    assert!(!recibo["saldo_vacaciones"].is_null());
}

#[sqlx::test]
async fn recibo_ajeno_404(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let cerrada = quincena(&e, 10, "primera", true).await;
    let borrador = quincena(&e, 10, "segunda", false).await;
    let ajeno = recibo_id(&pool, cerrada, e.supervisor.0).await;
    let propio_en_borrador = recibo_id(&pool, borrador, e.colaborador.0).await;
    for id in [ajeno, propio_en_borrador, 999_999] {
        let (estado, _) = leer(&e.app, &e.colaborador.1, &format!("/api/recibos/{id}")).await;
        assert_eq!(estado, StatusCode::NOT_FOUND, "recibo {id}");
    }
}

#[sqlx::test]
async fn gerencia_y_admin_no_tienen_recibos(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let planilla = quincena(&e, 10, "primera", true).await;
    let id = recibo_id(&pool, planilla, e.colaborador.0).await;
    let gerencia = persona_con_sesion(&pool, &e.app, "ger@empresa.com", Rol::Gerencia, Some(e.dep)).await;
    let admin = persona_con_sesion(&pool, &e.app, "adm@empresa.com", Rol::Admin, None).await;
    for cookie in [&gerencia.1, &admin.1] {
        for ruta in ["/api/recibos/mios".to_string(), format!("/api/recibos/{id}")] {
            let (estado, _) = leer(&e.app, cookie, &ruta).await;
            assert_eq!(estado, StatusCode::FORBIDDEN, "{ruta}");
        }
    }
    let (estado, _, _) = pedir(&e.app, "GET", "/api/recibos/mios", None, None).await;
    assert_eq!(estado, StatusCode::UNAUTHORIZED);
}

#[sqlx::test]
async fn el_xiii_se_ordena_por_su_fin_y_se_abre(pool: MySqlPool) {
    let e = escenario(&pool).await;
    // Partida 2 de 2026 (16-abr a 15-ago): sus 8 quincenas y el XIII, todo cerrado.
    let quincenas = [
        (4, "segunda"),
        (5, "primera"),
        (5, "segunda"),
        (6, "primera"),
        (6, "segunda"),
        (7, "primera"),
        (7, "segunda"),
        (8, "primera"),
    ];
    let mut ultima = 0;
    for (mes, mitad) in quincenas {
        ultima = quincena(&e, mes, mitad, true).await;
    }
    let (estado, _, decimo) = pedir(
        &e.app,
        "POST",
        "/api/planillas/decimo",
        Some(&e.rrhh.1),
        Some(json!({"anio": 2026, "partida": 2})),
    )
    .await;
    assert_eq!(estado, StatusCode::CREATED, "{decimo}");
    let decimo = decimo["id"].as_u64().unwrap();
    let (estado, _, cuerpo) =
        pedir(&e.app, "POST", &format!("/api/planillas/{decimo}/cerrar"), Some(&e.rrhh.1), None).await;
    assert_eq!(estado, StatusCode::OK, "{cuerpo}");

    // El XIII termina el 15-ago, igual que la última quincena, y se generó después: va primero aunque empiece antes.
    let (estado, lista) = leer(&e.app, &e.colaborador.1, "/api/recibos/mios").await;
    assert_eq!(estado, StatusCode::OK, "{lista}");
    let filas = lista.as_array().unwrap();
    assert_eq!(filas.len(), 9);
    let id_decimo = recibo_id(&pool, decimo, e.colaborador.0).await;
    assert_eq!(filas[0]["id"], id_decimo);
    assert_eq!(filas[0]["planilla"]["tipo"], "decimo");
    assert_eq!(filas[1]["id"], recibo_id(&pool, ultima, e.colaborador.0).await);

    let (estado, recibo) = leer(&e.app, &e.colaborador.1, &format!("/api/recibos/{id_decimo}")).await;
    assert_eq!(estado, StatusCode::OK, "{recibo}");
    assert_eq!(recibo["planilla"]["tipo"], "decimo");
    assert!(recibo["lineas"].as_array().unwrap().iter().any(|linea| linea["clase"] == "decimo"));
}
