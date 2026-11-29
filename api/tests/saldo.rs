//! Pruebas del saldo de vacaciones: mi saldo, empleados (solo RRHH), ajustes manuales y datos laborales.
//! Patrón: pruebas de integración contra MariaDB real (`#[sqlx::test]`) llamando al router sin red.
//! La fecha de ingreso se fija con SQL relativa a hoy para que las cifras no caduquen; las vacaciones usan la
//! semana 2027-03-01..07 (siempre en el futuro, sin feriados).

mod comun;

use axum::http::StatusCode;
use chrono::Duration;
use gestio_api::fechas::hoy_en_panama;
use gestio_api::roles::Rol;
use serde_json::{json, Value};
use sqlx::MySqlPool;

use comun::solicitudes::{departamento, pedir_permiso_de_dia, pedir_vacaciones, persona_con_sesion, tipo_permiso};
use comun::{app_de_prueba, pedir};

/// Una persona de RRHH y un colaborador del mismo departamento (sin supervisor: las solicitudes van a RRHH).
struct Escenario {
    app: axum::Router,
    rrhh_id: u64,
    cookie_rrhh: String,
    colaborador_id: u64,
    cookie_colaborador: String,
}

/// Arma el escenario básico; la persona de RRHH se llama "Rosa Recursos".
async fn escenario(pool: &MySqlPool) -> Escenario {
    let app = app_de_prueba(pool.clone()).await;
    let dep = departamento(pool, "Bodega", None, 5, 5).await;
    let (rrhh_id, cookie_rrhh) = persona_con_sesion(pool, &app, "rrhh@empresa.com", Rol::Rrhh, Some(dep)).await;
    renombrar(pool, rrhh_id, "Rosa", "Recursos").await;
    let (colaborador_id, cookie_colaborador) =
        persona_con_sesion(pool, &app, "col@empresa.com", Rol::Colaborador, Some(dep)).await;
    Escenario { app, rrhh_id, cookie_rrhh, colaborador_id, cookie_colaborador }
}

/// Cambia el nombre y el apellido de una persona.
async fn renombrar(pool: &MySqlPool, id: u64, nombre: &str, apellido: &str) {
    sqlx::query("UPDATE usuarios SET nombre = ?, apellido = ? WHERE id = ?")
        .bind(nombre)
        .bind(apellido)
        .bind(id)
        .execute(pool)
        .await
        .expect("renombrar");
}

/// Fija la fecha de ingreso `dias_atras` días antes de hoy (negativo = en el futuro).
async fn fijar_ingreso(pool: &MySqlPool, id: u64, dias_atras: i64) {
    sqlx::query("UPDATE usuarios SET fecha_ingreso = ? WHERE id = ?")
        .bind(hoy_en_panama() - Duration::days(dias_atras))
        .bind(id)
        .execute(pool)
        .await
        .expect("fijar ingreso");
}

/// `GET /api/saldo/mio`: devuelve el JSON del saldo propio.
async fn mi_saldo(app: &axum::Router, cookie: &str) -> Value {
    let (estado, _, json) = pedir(app, "GET", "/api/saldo/mio", Some(cookie), None).await;
    assert_eq!(estado, StatusCode::OK, "{json}");
    json
}

/// `POST /api/empleados/{id}/ajustes`.
async fn ajustar(app: &axum::Router, cookie: &str, id: u64, dias: Value, motivo: &str) -> (StatusCode, Value) {
    let ruta = format!("/api/empleados/{id}/ajustes");
    let (estado, _, json) = pedir(app, "POST", &ruta, Some(cookie), Some(json!({"dias": dias, "motivo": motivo}))).await;
    (estado, json)
}

/// RRHH decide una solicitud (aprobar-rrhh o rechazar).
async fn decidir(app: &axum::Router, cookie: &str, id: &Value, accion: &str, cuerpo: Value) -> Value {
    let ruta = format!("/api/solicitudes/{id}/{accion}");
    let (estado, _, json) = pedir(app, "POST", &ruta, Some(cookie), Some(cuerpo)).await;
    assert_eq!(estado, StatusCode::OK, "{json}");
    json
}

/// Cantidad de ajustes guardados.
async fn contar_ajustes(pool: &MySqlPool) -> i64 {
    let (total,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM ajustes_saldo").fetch_one(pool).await.unwrap();
    total
}

#[sqlx::test]
async fn mi_saldo_desde_la_fecha_de_ingreso(pool: MySqlPool) {
    let e = escenario(&pool).await;
    fijar_ingreso(&pool, e.colaborador_id, 330).await;
    let json = mi_saldo(&e.app, &e.cookie_colaborador).await;
    let ingreso = (hoy_en_panama() - Duration::days(330)).to_string();
    assert_eq!(json["fecha_ingreso"], ingreso.as_str());
    let saldo = &json["saldo"];
    assert_eq!(saldo["acumulados"], "30");
    assert_eq!(saldo["tomados"], "0");
    assert_eq!(saldo["en_tramite"], "0");
    assert_eq!(saldo["ajustes"], "0");
    assert_eq!(saldo["disponibles"], "30");
    assert_eq!(saldo["disponibles_enteros"], 30);
    assert_eq!(json["ajustes"], json!([]));
}

#[sqlx::test]
async fn vacaciones_pendientes_son_en_tramite_y_aprobadas_tomadas(pool: MySqlPool) {
    let e = escenario(&pool).await;
    fijar_ingreso(&pool, e.colaborador_id, 330).await;
    // 2027-03-01..07 son 7 días calendario (incluye el fin de semana).
    let (estado, solicitud) = pedir_vacaciones(&e.app, &e.cookie_colaborador, "2027-03-01", "2027-03-07").await;
    assert_eq!(estado, StatusCode::CREATED, "{solicitud}");
    let saldo = mi_saldo(&e.app, &e.cookie_colaborador).await["saldo"].clone();
    assert_eq!((&saldo["en_tramite"], &saldo["tomados"], &saldo["disponibles"]), (&json!("7"), &json!("0"), &json!("30")));

    decidir(&e.app, &e.cookie_rrhh, &solicitud["id"], "aprobar-rrhh", json!({})).await;
    let saldo = mi_saldo(&e.app, &e.cookie_colaborador).await["saldo"].clone();
    assert_eq!((&saldo["en_tramite"], &saldo["tomados"], &saldo["disponibles"]), (&json!("0"), &json!("7"), &json!("23")));

    // Un permiso de día aprobado no toca el saldo.
    let tramite = tipo_permiso(&pool, "Trámite personal").await;
    let (_, permiso) = pedir_permiso_de_dia(&e.app, &e.cookie_colaborador, tramite, "2027-03-10").await;
    let saldo = mi_saldo(&e.app, &e.cookie_colaborador).await["saldo"].clone();
    assert_eq!((&saldo["en_tramite"], &saldo["disponibles"]), (&json!("0"), &json!("23")));
    decidir(&e.app, &e.cookie_rrhh, &permiso["id"], "aprobar-rrhh", json!({})).await;
    let saldo = mi_saldo(&e.app, &e.cookie_colaborador).await["saldo"].clone();
    assert_eq!((&saldo["tomados"], &saldo["disponibles"]), (&json!("7"), &json!("23")));
}

#[sqlx::test]
async fn cancelar_una_aprobada_devuelve_los_dias(pool: MySqlPool) {
    let e = escenario(&pool).await;
    fijar_ingreso(&pool, e.colaborador_id, 330).await;
    let (_, solicitud) = pedir_vacaciones(&e.app, &e.cookie_colaborador, "2027-03-01", "2027-03-07").await;
    decidir(&e.app, &e.cookie_rrhh, &solicitud["id"], "aprobar-rrhh", json!({})).await;
    assert_eq!(mi_saldo(&e.app, &e.cookie_colaborador).await["saldo"]["disponibles"], "23");

    let ruta = format!("/api/solicitudes/{}/cancelar", solicitud["id"]);
    let (estado, _, _) = pedir(&e.app, "POST", &ruta, Some(&e.cookie_colaborador), None).await;
    assert_eq!(estado, StatusCode::OK);
    let saldo = mi_saldo(&e.app, &e.cookie_colaborador).await["saldo"].clone();
    assert_eq!((&saldo["tomados"], &saldo["disponibles"]), (&json!("0"), &json!("30")));
}

#[sqlx::test]
async fn rechazada_sale_de_tramite(pool: MySqlPool) {
    let e = escenario(&pool).await;
    fijar_ingreso(&pool, e.colaborador_id, 330).await;
    let (_, solicitud) = pedir_vacaciones(&e.app, &e.cookie_colaborador, "2027-03-01", "2027-03-07").await;
    assert_eq!(mi_saldo(&e.app, &e.cookie_colaborador).await["saldo"]["en_tramite"], "7");
    decidir(&e.app, &e.cookie_rrhh, &solicitud["id"], "rechazar", json!({"motivo": "Temporada alta"})).await;
    let saldo = mi_saldo(&e.app, &e.cookie_colaborador).await["saldo"].clone();
    assert_eq!((&saldo["en_tramite"], &saldo["tomados"], &saldo["disponibles"]), (&json!("0"), &json!("0"), &json!("30")));
}

#[sqlx::test]
async fn sin_fecha_de_ingreso_acumula_cero(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let json = mi_saldo(&e.app, &e.cookie_colaborador).await;
    assert_eq!(json["fecha_ingreso"], Value::Null);
    assert_eq!((&json["saldo"]["acumulados"], &json["saldo"]["disponibles"]), (&json!("0"), &json!("0")));
    // Con fecha de ingreso futura tampoco acumula y nada falla.
    fijar_ingreso(&pool, e.colaborador_id, -10).await;
    let json = mi_saldo(&e.app, &e.cookie_colaborador).await;
    assert_eq!((&json["saldo"]["acumulados"], &json["saldo"]["disponibles_enteros"]), (&json!("0"), &json!(0)));
}

#[sqlx::test]
async fn rrhh_ajusta_con_motivo_y_queda_auditado(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let (estado, json) = ajustar(&e.app, &e.cookie_rrhh, e.colaborador_id, json!(12.5), "  Saldo inicial  ").await;
    assert_eq!(estado, StatusCode::CREATED, "{json}");
    assert_eq!((&json["saldo"]["ajustes"], &json["saldo"]["disponibles"]), (&json!("12.5"), &json!("12.5")));
    assert_eq!(json["ajustes"][0]["dias"], "12.5");
    assert_eq!(json["ajustes"][0]["motivo"], "Saldo inicial");
    assert_eq!(json["ajustes"][0]["registrado_por"], "Rosa Recursos");

    // Un segundo ajuste negativo: el más reciente va primero.
    let (estado, json) = ajustar(&e.app, &e.cookie_rrhh, e.colaborador_id, json!("-2"), "Descuento").await;
    assert_eq!(estado, StatusCode::CREATED);
    assert_eq!(json["ajustes"][0]["motivo"], "Descuento");
    assert_eq!(json["ajustes"].as_array().unwrap().len(), 2);
    assert_eq!(json["saldo"]["disponibles"], "10.5");

    // La persona ve su historial en su portal.
    let propio = mi_saldo(&e.app, &e.cookie_colaborador).await;
    assert_eq!(propio["saldo"]["disponibles"], "10.5");
    assert_eq!(propio["ajustes"][1]["registrado_por"], "Rosa Recursos");

    // Auditoría: el primer evento (id menor) trae lo anterior y lo nuevo; el actor es RRHH.
    let (anterior, nuevo, actor, entidad, entidad_id): (String, String, Option<u64>, String, Option<String>) = sqlx::query_as(
        "SELECT CAST(valor_anterior AS CHAR), CAST(valor_nuevo AS CHAR), usuario_id, entidad, entidad_id \
         FROM auditoria WHERE accion = 'saldo_ajustado' ORDER BY id ASC LIMIT 1",
    )
    .fetch_one(&pool)
    .await
    .expect("evento saldo_ajustado");
    let anterior: Value = serde_json::from_str(&anterior).unwrap();
    let nuevo: Value = serde_json::from_str(&nuevo).unwrap();
    assert_eq!(anterior, json!({"disponibles": "0"}));
    assert_eq!(nuevo, json!({"disponibles": "12.5", "dias": "12.5", "motivo": "Saldo inicial"}));
    assert_eq!((actor, entidad.as_str()), (Some(e.rrhh_id), "usuario"));
    assert_eq!(entidad_id, Some(e.colaborador_id.to_string()));
}

#[sqlx::test]
async fn ajuste_sin_motivo_o_con_dias_invalidos_se_rechaza(pool: MySqlPool) {
    let e = escenario(&pool).await;
    for motivo in ["   ".to_string(), "x".repeat(301)] {
        let (estado, json) = ajustar(&e.app, &e.cookie_rrhh, e.colaborador_id, json!(1), &motivo).await;
        assert_eq!((estado, json["error"].as_str()), (StatusCode::BAD_REQUEST, Some("motivo_invalido")));
    }
    for dias in [json!(0), json!(366), json!(-366), json!(1.005), json!("1.005")] {
        let (estado, json) = ajustar(&e.app, &e.cookie_rrhh, e.colaborador_id, dias.clone(), "Motivo").await;
        assert_eq!((estado, json["error"].as_str()), (StatusCode::BAD_REQUEST, Some("dias_invalidos")), "{dias}");
    }
    assert_eq!(contar_ajustes(&pool).await, 0);
    // El límite exacto sí pasa, y 300 caracteres de motivo también.
    let (estado, _) = ajustar(&e.app, &e.cookie_rrhh, e.colaborador_id, json!(365), &"x".repeat(300)).await;
    assert_eq!(estado, StatusCode::CREATED);
}

#[sqlx::test]
async fn solo_rrhh_ve_y_ajusta(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let dep = departamento(&pool, "Ventas", None, 5, 5).await;
    let id = e.colaborador_id;
    let rutas = [
        ("GET", "/api/empleados".to_string(), None),
        ("GET", format!("/api/empleados/{id}"), None),
        ("POST", format!("/api/empleados/{id}/ajustes"), Some(json!({"dias": 1, "motivo": "x"}))),
        ("PUT", format!("/api/empleados/{id}/datos-laborales"), Some(json!({"salario_mensual": 100}))),
    ];
    let intrusos = [
        ("colaborador", Rol::Colaborador),
        ("supervisor", Rol::Supervisor),
        ("gerencia", Rol::Gerencia),
        ("admin", Rol::Admin),
    ];
    for (nombre, rol) in intrusos {
        let (_, cookie) = persona_con_sesion(&pool, &e.app, &format!("{nombre}@empresa.com"), rol, Some(dep)).await;
        for (metodo, ruta, cuerpo) in &rutas {
            let (estado, _, json) = pedir(&e.app, metodo, ruta, Some(&cookie), cuerpo.clone()).await;
            assert_eq!((estado, json["error"].as_str()), (StatusCode::FORBIDDEN, Some("prohibido")), "{nombre} {metodo} {ruta}");
        }
    }
    for (metodo, ruta, cuerpo) in &rutas {
        let (estado, _, json) = pedir(&e.app, metodo, ruta, None, cuerpo.clone()).await;
        assert_eq!((estado, json["error"].as_str()), (StatusCode::UNAUTHORIZED, Some("no_autenticado")), "{metodo} {ruta}");
    }
    // Sin la cabecera X-Gestio, las escrituras se rechazan antes de llegar al servicio.
    let peticion = axum::http::Request::builder()
        .method("POST")
        .uri(format!("/api/empleados/{id}/ajustes"))
        .header("Cookie", &e.cookie_rrhh)
        .header("Content-Type", "application/json")
        .body(axum::body::Body::from(json!({"dias": 1, "motivo": "x"}).to_string()))
        .unwrap();
    let respuesta = tower::ServiceExt::oneshot(e.app.clone(), peticion).await.unwrap();
    assert_eq!(respuesta.status(), StatusCode::FORBIDDEN);
    let bytes = http_body_util::BodyExt::collect(respuesta.into_body()).await.unwrap().to_bytes();
    let json: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(json["error"], "csrf");
    assert_eq!(contar_ajustes(&pool).await, 0);
}

#[sqlx::test]
async fn gerencia_y_admin_no_tienen_saldo(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let (gerencia_id, cookie_gerencia) = persona_con_sesion(&pool, &e.app, "ger@empresa.com", Rol::Gerencia, None).await;
    let (admin_id, cookie_admin) = persona_con_sesion(&pool, &e.app, "adm@empresa.com", Rol::Admin, None).await;
    for cookie in [&cookie_gerencia, &cookie_admin] {
        let (estado, _, json) = pedir(&e.app, "GET", "/api/saldo/mio", Some(cookie), None).await;
        assert_eq!((estado, json["error"].as_str()), (StatusCode::FORBIDDEN, Some("prohibido")));
    }
    let (inactivo_id, _) = persona_con_sesion(&pool, &e.app, "baja@empresa.com", Rol::Colaborador, None).await;
    sqlx::query("UPDATE usuarios SET activo = FALSE WHERE id = ?").bind(inactivo_id).execute(&pool).await.unwrap();
    for id in [gerencia_id, admin_id, inactivo_id, 999_999] {
        let (estado, json) = ajustar(&e.app, &e.cookie_rrhh, id, json!(1), "Motivo").await;
        assert_eq!((estado, json["error"].as_str()), (StatusCode::NOT_FOUND, Some("no_encontrado")), "id {id}");
        let (estado, _, _) = pedir(&e.app, "GET", &format!("/api/empleados/{id}"), Some(&e.cookie_rrhh), None).await;
        assert_eq!(estado, StatusCode::NOT_FOUND, "id {id}");
    }
    assert_eq!(contar_ajustes(&pool).await, 0);
}

#[sqlx::test]
async fn nadie_ve_el_saldo_de_otro(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let dep = departamento(&pool, "Ventas", None, 5, 5).await;
    let (otro_id, cookie_otro) = persona_con_sesion(&pool, &e.app, "otro@empresa.com", Rol::Colaborador, Some(dep)).await;
    ajustar(&e.app, &e.cookie_rrhh, e.colaborador_id, json!(3), "Uno").await;
    ajustar(&e.app, &e.cookie_rrhh, otro_id, json!(8), "Otro").await;
    assert_eq!(mi_saldo(&e.app, &e.cookie_colaborador).await["saldo"]["disponibles"], "3");
    assert_eq!(mi_saldo(&e.app, &cookie_otro).await["saldo"]["disponibles"], "8");
    // Un colaborador no puede pedir el de otro por ningún camino.
    let (estado, _, _) = pedir(&e.app, "GET", &format!("/api/empleados/{otro_id}"), Some(&e.cookie_colaborador), None).await;
    assert_eq!(estado, StatusCode::FORBIDDEN);
}

#[sqlx::test]
async fn los_ajustes_no_se_pueden_modificar_ni_borrar(pool: MySqlPool) {
    let e = escenario(&pool).await;
    ajustar(&e.app, &e.cookie_rrhh, e.colaborador_id, json!(5), "Original").await;
    let actualizar = sqlx::query("UPDATE ajustes_saldo SET dias = 99").execute(&pool).await;
    assert!(actualizar.unwrap_err().to_string().contains("Los ajustes de saldo no se pueden modificar"));
    let borrar = sqlx::query("DELETE FROM ajustes_saldo").execute(&pool).await;
    assert!(borrar.unwrap_err().to_string().contains("Los ajustes de saldo no se pueden modificar"));
    assert_eq!(contar_ajustes(&pool).await, 1);
}

#[sqlx::test]
async fn empleados_paginados_y_con_busqueda(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let dep = departamento(&pool, "Ventas", None, 5, 5).await;
    let (sup_id, _) = persona_con_sesion(&pool, &e.app, "sup@empresa.com", Rol::Supervisor, Some(dep)).await;
    let (c2_id, _) = persona_con_sesion(&pool, &e.app, "c2@empresa.com", Rol::Colaborador, Some(dep)).await;
    let (c3_id, _) = persona_con_sesion(&pool, &e.app, "c3@empresa.com", Rol::Colaborador, None).await;
    persona_con_sesion(&pool, &e.app, "ger@empresa.com", Rol::Gerencia, None).await;
    persona_con_sesion(&pool, &e.app, "adm@empresa.com", Rol::Admin, None).await;
    let (baja_id, _) = persona_con_sesion(&pool, &e.app, "baja@empresa.com", Rol::Colaborador, None).await;
    sqlx::query("UPDATE usuarios SET activo = FALSE WHERE id = ?").bind(baja_id).execute(&pool).await.unwrap();
    // Apellidos distintos fijan el orden: Alvarado, Beltrán, Castro, Díaz, Recursos.
    renombrar(&pool, e.colaborador_id, "Luis", "Alvarado").await;
    renombrar(&pool, sup_id, "Sara", "Beltrán").await;
    renombrar(&pool, c2_id, "Cien%", "Castro").await;
    renombrar(&pool, c3_id, "Dora", "Díaz").await;
    fijar_ingreso(&pool, e.colaborador_id, 330).await;
    ajustar(&e.app, &e.cookie_rrhh, e.colaborador_id, json!(2.5), "Extra").await;

    let ruta = "/api/empleados?pagina=1&por_pagina=2";
    let (estado, _, json) = pedir(&e.app, "GET", ruta, Some(&e.cookie_rrhh), None).await;
    assert_eq!(estado, StatusCode::OK, "{json}");
    assert_eq!((&json["total"], &json["total_paginas"], &json["pagina"], &json["por_pagina"]), (&json!(5), &json!(3), &json!(1), &json!(2)));
    let primeros = json["empleados"].as_array().unwrap();
    assert_eq!(primeros.len(), 2);
    let luis = &primeros[0];
    assert_eq!(luis["nombre_completo"], "Luis Alvarado");
    assert_eq!(luis["id"], e.colaborador_id);
    assert_eq!(luis["rol"], "colaborador");
    assert_eq!(luis["cedula"], "CED-col");
    assert_eq!(luis["departamento"]["nombre"], "Bodega");
    assert_eq!((&luis["saldo"]["acumulados"], &luis["saldo"]["ajustes"], &luis["saldo"]["disponibles"]), (&json!("30"), &json!("2.5"), &json!("32.5")));
    assert_eq!(luis["saldo"]["disponibles_enteros"], 32);
    assert_eq!(primeros[1]["nombre_completo"], "Sara Beltrán");
    assert_eq!(primeros[1]["saldo"]["disponibles"], "0");

    let (_, _, json) = pedir(&e.app, "GET", "/api/empleados?pagina=3&por_pagina=2", Some(&e.cookie_rrhh), None).await;
    let ultima = json["empleados"].as_array().unwrap();
    assert_eq!(ultima.len(), 1);
    assert_eq!(ultima[0]["nombre_completo"], "Rosa Recursos");
    assert_eq!(ultima[0]["id"], e.rrhh_id);

    // Sin departamento: `departamento` es null.
    let (_, _, json) = pedir(&e.app, "GET", "/api/empleados?buscar=Dora", Some(&e.cookie_rrhh), None).await;
    assert_eq!((&json["total"], &json["empleados"][0]["departamento"]), (&json!(1), &Value::Null));
    // Búsqueda por cédula y por apellido, sin distinguir mayúsculas.
    let (_, _, json) = pedir(&e.app, "GET", "/api/empleados?buscar=ced-c2", Some(&e.cookie_rrhh), None).await;
    assert_eq!((&json["total"], &json["empleados"][0]["id"]), (&json!(1), &json!(c2_id)));
    let (_, _, json) = pedir(&e.app, "GET", "/api/empleados?buscar=%20beltr", Some(&e.cookie_rrhh), None).await;
    assert_eq!(json["total"], 1);
    // Un `%` literal no es comodín: solo encuentra a quien lo tiene en el nombre.
    let (_, _, json) = pedir(&e.app, "GET", "/api/empleados?buscar=%25", Some(&e.cookie_rrhh), None).await;
    assert_eq!((&json["total"], &json["empleados"][0]["id"]), (&json!(1), &json!(c2_id)));
    let (_, _, json) = pedir(&e.app, "GET", "/api/empleados?buscar=_", Some(&e.cookie_rrhh), None).await;
    assert_eq!(json["total"], 0);
    // Gerencia, admin e inactivos no aparecen aunque se busquen.
    let (_, _, json) = pedir(&e.app, "GET", "/api/empleados?buscar=baja", Some(&e.cookie_rrhh), None).await;
    assert_eq!(json["total"], 0);
    let (_, _, json) = pedir(&e.app, "GET", "/api/empleados?buscar=ger", Some(&e.cookie_rrhh), None).await;
    assert_eq!(json["total"], 0);

    // Paginación inválida y búsqueda demasiado larga.
    for (consulta, codigo) in [
        ("pagina=0", "pagina_invalida"),
        ("por_pagina=0", "por_pagina_invalido"),
        ("por_pagina=101", "por_pagina_invalido"),
    ] {
        let (estado, _, json) = pedir(&e.app, "GET", &format!("/api/empleados?{consulta}"), Some(&e.cookie_rrhh), None).await;
        assert_eq!((estado, json["error"].as_str()), (StatusCode::BAD_REQUEST, Some(codigo)));
    }
    let larga = "a".repeat(81);
    let (estado, _, json) = pedir(&e.app, "GET", &format!("/api/empleados?buscar={larga}"), Some(&e.cookie_rrhh), None).await;
    assert_eq!((estado, json["error"].as_str()), (StatusCode::BAD_REQUEST, Some("busqueda_invalida")));
}

#[sqlx::test]
async fn rrhh_completa_datos_laborales_pero_no_los_suyos(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let ruta = format!("/api/empleados/{}/datos-laborales", e.colaborador_id);
    let ingreso = (hoy_en_panama() - Duration::days(330)).to_string();
    let cuerpo = json!({"fecha_ingreso": ingreso, "salario_mensual": "1200.50"});
    let (estado, _, json) = pedir(&e.app, "PUT", &ruta, Some(&e.cookie_rrhh), Some(cuerpo)).await;
    assert_eq!(estado, StatusCode::OK, "{json}");
    assert_eq!(json["fecha_ingreso"], ingreso.as_str());
    assert_eq!(json["salario_mensual"], "1200.50");
    assert_eq!(json["saldo"]["disponibles"], "30");
    assert_eq!(mi_saldo(&e.app, &e.cookie_colaborador).await["saldo"]["acumulados"], "30");

    let (anterior, nuevo, actor): (String, String, Option<u64>) = sqlx::query_as(
        "SELECT CAST(valor_anterior AS CHAR), CAST(valor_nuevo AS CHAR), usuario_id FROM auditoria \
         WHERE accion = 'usuario_editado' AND entidad_id = ? ORDER BY id DESC LIMIT 1",
    )
    .bind(e.colaborador_id.to_string())
    .fetch_one(&pool)
    .await
    .expect("evento usuario_editado");
    let (anterior, nuevo): (Value, Value) = (serde_json::from_str(&anterior).unwrap(), serde_json::from_str(&nuevo).unwrap());
    assert_eq!(anterior["fecha_ingreso"], Value::Null);
    assert_eq!(nuevo["fecha_ingreso"], ingreso.as_str());
    assert_eq!(actor, Some(e.rrhh_id));

    // Solo se envía lo que cambia: el salario no se toca si no viene.
    let (estado, _, json) = pedir(&e.app, "PUT", &ruta, Some(&e.cookie_rrhh), Some(json!({"salario_mensual": 1300}))).await;
    assert_eq!((estado, json["fecha_ingreso"].as_str()), (StatusCode::OK, Some(ingreso.as_str())));
    assert_eq!(json["salario_mensual"], "1300.00");

    // Fecha futura o anterior a 1950: 400.
    for fecha in [(hoy_en_panama() + Duration::days(1)).to_string(), "1949-12-31".to_string()] {
        let (estado, _, json) =
            pedir(&e.app, "PUT", &ruta, Some(&e.cookie_rrhh), Some(json!({"fecha_ingreso": fecha}))).await;
        assert_eq!((estado, json["error"].as_str()), (StatusCode::BAD_REQUEST, Some("fecha_ingreso_invalida")), "{fecha}");
    }
    // Los datos propios los cambia el Admin: 409.
    let propia = format!("/api/empleados/{}/datos-laborales", e.rrhh_id);
    let (estado, _, json) = pedir(&e.app, "PUT", &propia, Some(&e.cookie_rrhh), Some(json!({"salario_mensual": 9999}))).await;
    assert_eq!((estado, json["error"].as_str()), (StatusCode::CONFLICT, Some("datos_propios")));
    assert_eq!(json["mensaje"], "Tus propios datos laborales los cambia el Administrador.");
    // Una gerencia no es empleado: 404.
    let (ger_id, _) = persona_con_sesion(&pool, &e.app, "ger@empresa.com", Rol::Gerencia, None).await;
    let (estado, _, _) = pedir(
        &e.app,
        "PUT",
        &format!("/api/empleados/{ger_id}/datos-laborales"),
        Some(&e.cookie_rrhh),
        Some(json!({"salario_mensual": 1})),
    )
    .await;
    assert_eq!(estado, StatusCode::NOT_FOUND);
}

#[sqlx::test]
async fn dos_de_rrhh_se_ajustan_a_la_vez(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let (segundo_id, cookie_segundo) = persona_con_sesion(&pool, &e.app, "rrhh2@empresa.com", Rol::Rrhh, None).await;
    for ronda in 0..20 {
        let ((estado_a, json_a), (estado_b, json_b)) = tokio::join!(
            ajustar(&e.app, &e.cookie_rrhh, segundo_id, json!(1), "Cruzado"),
            ajustar(&e.app, &cookie_segundo, e.rrhh_id, json!(2), "Cruzado"),
        );
        assert_eq!((estado_a, estado_b), (StatusCode::CREATED, StatusCode::CREATED), "ronda {ronda}: {json_a} {json_b}");
    }
    assert_eq!(mi_saldo(&e.app, &cookie_segundo).await["saldo"]["ajustes"], "20");
    assert_eq!(mi_saldo(&e.app, &e.cookie_rrhh).await["saldo"]["ajustes"], "40");
    assert_eq!(contar_ajustes(&pool).await, 40);
}
