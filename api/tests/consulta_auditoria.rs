//! Pruebas de la consulta de auditoría: roles, orden y paginación, filtros (persona, tipo, fechas de Panamá),
//! ocultar al Admin ante RRHH, formato del evento y lista de personas para el filtro. Los eventos se insertan
//! directo con `creado_en` fijo (la tabla solo admite INSERT). Los inicios de sesión de la propia prueba también
//! se auditan, así que cada prueba filtra por una persona sin sesión (`sujeto`) o por un tipo que no sea `sesion`.
//! Patrón: pruebas de integración contra MariaDB real (`#[sqlx::test]`) llamando al router sin red.

mod comun;

use axum::http::StatusCode;
use gestio_api::roles::Rol;
use serde_json::{json, Value};
use sqlx::MySqlPool;

use comun::solicitudes::persona_con_sesion;
use comun::{app_de_prueba, crear_usuario, pedir};

/// Datos de un evento a insertar a mano; lo no indicado queda en `None`.
#[derive(Default)]
struct Evento<'a> {
    usuario_id: Option<u64>,
    en_nombre_de: Option<u64>,
    accion: &'a str,
    entidad: &'a str,
    entidad_id: Option<String>,
    creado_en: &'a str,
    valor_anterior: Option<Value>,
    valor_nuevo: Option<Value>,
    ip: Option<&'a str>,
}

/// Inserta el evento con su `creado_en` (UTC) y devuelve su id.
async fn insertar(pool: &MySqlPool, evento: Evento<'_>) -> u64 {
    sqlx::query(
        "INSERT INTO auditoria (usuario_id, en_nombre_de, accion, entidad, entidad_id, valor_anterior, valor_nuevo, ip, creado_en) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(evento.usuario_id)
    .bind(evento.en_nombre_de)
    .bind(evento.accion)
    .bind(evento.entidad)
    .bind(evento.entidad_id)
    .bind(evento.valor_anterior)
    .bind(evento.valor_nuevo)
    .bind(evento.ip)
    .bind(evento.creado_en)
    .execute(pool)
    .await
    .expect("insertar evento")
    .last_insert_id()
}

/// Evento simple de saldo hecho por la persona, en la fecha UTC dada.
async fn evento_de(pool: &MySqlPool, persona_id: u64, accion: &str, creado_en: &str) -> u64 {
    insertar(pool, Evento { usuario_id: Some(persona_id), accion, entidad: "saldo", creado_en, ..Default::default() }).await
}

/// Persona sin sesión (no genera eventos de login) con el nombre dado.
async fn sujeto(pool: &MySqlPool, correo: &str, rol: Rol) -> u64 {
    crear_usuario(pool, correo, comun::solicitudes::CONTRASENA, rol, false).await
}

/// Ids de los eventos de una página del JSON, en el orden recibido.
fn ids(cuerpo: &Value) -> Vec<u64> {
    cuerpo["eventos"].as_array().expect("eventos").iter().map(|e| e["id"].as_u64().expect("id")).collect()
}

async fn contar_eventos(pool: &MySqlPool) -> i64 {
    sqlx::query_scalar("SELECT COUNT(*) FROM auditoria").fetch_one(pool).await.expect("contar")
}

#[sqlx::test(migrations = "./migrations")]
async fn solo_rrhh_y_admin(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let mut cookies = Vec::new();
    for (rol, correo) in [
        (Rol::Colaborador, "c@e.com"),
        (Rol::Supervisor, "s@e.com"),
        (Rol::Gerencia, "g@e.com"),
        (Rol::Rrhh, "r@e.com"),
        (Rol::Admin, "a@e.com"),
    ] {
        cookies.push((rol, persona_con_sesion(&pool, &app, correo, rol, None).await.1));
    }
    for ruta in ["/api/auditoria", "/api/auditoria/personas"] {
        let (estado, _, _) = pedir(&app, "GET", ruta, None, None).await;
        assert_eq!(estado, StatusCode::UNAUTHORIZED, "{ruta} sin sesión");
        for (rol, cookie) in &cookies {
            let (estado, _, _) = pedir(&app, "GET", ruta, Some(cookie), None).await;
            let esperado = if matches!(rol, Rol::Rrhh | Rol::Admin) { StatusCode::OK } else { StatusCode::FORBIDDEN };
            assert_eq!(estado, esperado, "{ruta} como {rol:?}");
        }
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn reciente_primero_y_paginado(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let (_, cookie) = persona_con_sesion(&pool, &app, "rrhh@e.com", Rol::Rrhh, None).await;
    let persona = sujeto(&pool, "sujeto@e.com", Rol::Colaborador).await;
    let mut creados = Vec::new();
    for minuto in 0..25 {
        creados.push(evento_de(&pool, persona, "saldo_ajustado", &format!("2026-11-10 10:{minuto:02}:00.000")).await);
    }
    let ruta = format!("/api/auditoria?persona_id={persona}&por_pagina=10&pagina=3");
    let (estado, _, cuerpo) = pedir(&app, "GET", &ruta, Some(&cookie), None).await;
    assert_eq!(estado, StatusCode::OK);
    assert_eq!(ids(&cuerpo), vec![creados[4], creados[3], creados[2], creados[1], creados[0]]);
    assert_eq!((cuerpo["pagina"].as_u64(), cuerpo["por_pagina"].as_u64()), (Some(3), Some(10)));
    assert_eq!((cuerpo["total"].as_u64(), cuerpo["total_paginas"].as_u64()), (Some(25), Some(3)));

    let ruta = format!("/api/auditoria?persona_id={persona}");
    let (_, _, cuerpo) = pedir(&app, "GET", &ruta, Some(&cookie), None).await;
    assert_eq!(ids(&cuerpo).len(), 20);
    assert_eq!(ids(&cuerpo)[0], creados[24]);
}

#[sqlx::test(migrations = "./migrations")]
async fn filtra_por_persona(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let (_, cookie) = persona_con_sesion(&pool, &app, "rrhh@e.com", Rol::Rrhh, None).await;
    let ana = sujeto(&pool, "ana@e.com", Rol::Colaborador).await;
    let otra = sujeto(&pool, "otra@e.com", Rol::Colaborador).await;
    let hecho_por = evento_de(&pool, ana, "saldo_ajustado", "2026-11-10 10:00:00.000").await;
    let a_nombre_de = insertar(
        &pool,
        Evento { usuario_id: Some(otra), en_nombre_de: Some(ana), accion: "solicitud_creada", entidad: "solicitud", creado_en: "2026-11-10 10:01:00.000", ..Default::default() },
    )
    .await;
    let sobre_su_usuario = insertar(
        &pool,
        Evento { usuario_id: Some(otra), accion: "usuario_editado", entidad: "usuario", entidad_id: Some(ana.to_string()), creado_en: "2026-11-10 10:02:00.000", ..Default::default() },
    )
    .await;
    // Ruido: otra persona, y una entidad que no es usuario con el mismo id de texto.
    evento_de(&pool, otra, "saldo_ajustado", "2026-11-10 10:03:00.000").await;
    insertar(
        &pool,
        Evento { usuario_id: Some(otra), accion: "solicitud_creada", entidad: "solicitud", entidad_id: Some(ana.to_string()), creado_en: "2026-11-10 10:04:00.000", ..Default::default() },
    )
    .await;
    let ruta = format!("/api/auditoria?persona_id={ana}");
    let (estado, _, cuerpo) = pedir(&app, "GET", &ruta, Some(&cookie), None).await;
    assert_eq!(estado, StatusCode::OK);
    assert_eq!(ids(&cuerpo), vec![sobre_su_usuario, a_nombre_de, hecho_por]);
    assert_eq!(cuerpo["total"], 3);
}

#[sqlx::test(migrations = "./migrations")]
async fn filtra_por_tipo(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let (_, cookie) = persona_con_sesion(&pool, &app, "rrhh@e.com", Rol::Rrhh, None).await;
    let persona = sujeto(&pool, "sujeto@e.com", Rol::Colaborador).await;
    let parametros = evento_de(&pool, persona, "parametros_planilla_cambiados", "2026-11-10 10:00:00.000").await;
    let bono = evento_de(&pool, persona, "bono_creado", "2026-11-10 10:01:00.000").await;
    evento_de(&pool, persona, "saldo_ajustado", "2026-11-10 10:02:00.000").await;
    let ruta = format!("/api/auditoria?persona_id={persona}&tipo=planilla");
    let (estado, _, cuerpo) = pedir(&app, "GET", &ruta, Some(&cookie), None).await;
    assert_eq!(estado, StatusCode::OK);
    assert_eq!(ids(&cuerpo), vec![bono, parametros]);
    assert_eq!(cuerpo["total"], 2);

    for malo in ["xyz", "otros"] {
        let ruta = format!("/api/auditoria?tipo={malo}");
        let (estado, _, cuerpo) = pedir(&app, "GET", &ruta, Some(&cookie), None).await;
        assert_eq!(estado, StatusCode::BAD_REQUEST);
        assert_eq!(cuerpo["error"], "tipo_invalido");
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn rango_de_fechas_en_hora_de_panama(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let (_, cookie) = persona_con_sesion(&pool, &app, "rrhh@e.com", Rol::Rrhh, None).await;
    let persona = sujeto(&pool, "sujeto@e.com", Rol::Colaborador).await;
    // 04:30 UTC del 6 es 23:30 del 5 en Panamá; 05:00 UTC del 6 es 00:00 del 6.
    let del_cinco = evento_de(&pool, persona, "saldo_ajustado", "2026-12-06 04:30:00.000").await;
    let del_seis = evento_de(&pool, persona, "saldo_ajustado", "2026-12-06 05:00:00.000").await;
    let base = format!("/api/auditoria?persona_id={persona}");

    let (_, _, cuerpo) = pedir(&app, "GET", &format!("{base}&hasta=2026-12-05"), Some(&cookie), None).await;
    assert_eq!(ids(&cuerpo), vec![del_cinco]);
    let (_, _, cuerpo) = pedir(&app, "GET", &format!("{base}&desde=2026-12-06"), Some(&cookie), None).await;
    assert_eq!(ids(&cuerpo), vec![del_seis]);
    let (_, _, cuerpo) = pedir(&app, "GET", &format!("{base}&desde=2026-12-05&hasta=2026-12-06"), Some(&cookie), None).await;
    assert_eq!(ids(&cuerpo), vec![del_seis, del_cinco]);

    let (estado, _, cuerpo) = pedir(&app, "GET", &format!("{base}&desde=2026-12-06&hasta=2026-12-05"), Some(&cookie), None).await;
    assert_eq!(estado, StatusCode::BAD_REQUEST);
    assert_eq!(cuerpo["error"], "rango_invalido");
}

#[sqlx::test(migrations = "./migrations")]
async fn paginacion_invalida(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let (_, cookie) = persona_con_sesion(&pool, &app, "rrhh@e.com", Rol::Rrhh, None).await;
    let (estado, _, cuerpo) = pedir(&app, "GET", "/api/auditoria?pagina=0", Some(&cookie), None).await;
    assert_eq!((estado, cuerpo["error"].as_str()), (StatusCode::BAD_REQUEST, Some("pagina_invalida")));
    let (estado, _, cuerpo) = pedir(&app, "GET", "/api/auditoria?por_pagina=101", Some(&cookie), None).await;
    assert_eq!((estado, cuerpo["error"].as_str()), (StatusCode::BAD_REQUEST, Some("por_pagina_invalido")));
}

#[sqlx::test(migrations = "./migrations")]
async fn rrhh_no_ve_eventos_del_admin(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let (_, cookie_rrhh) = persona_con_sesion(&pool, &app, "rrhh@e.com", Rol::Rrhh, None).await;
    let (admin, cookie_admin) = persona_con_sesion(&pool, &app, "admin@e.com", Rol::Admin, None).await;
    let persona = sujeto(&pool, "sujeto@e.com", Rol::Colaborador).await;
    let normal = evento_de(&pool, persona, "saldo_ajustado", "2026-11-10 10:00:00.000").await;
    let del_admin = evento_de(&pool, admin, "saldo_ajustado", "2026-11-10 10:01:00.000").await;
    let a_nombre_del_admin = insertar(
        &pool,
        Evento { usuario_id: Some(persona), en_nombre_de: Some(admin), accion: "saldo_ajustado", entidad: "saldo", creado_en: "2026-11-10 10:02:00.000", ..Default::default() },
    )
    .await;
    let sobre_el_admin = insertar(
        &pool,
        Evento { usuario_id: Some(persona), accion: "saldo_ajustado", entidad: "usuario", entidad_id: Some(admin.to_string()), creado_en: "2026-11-10 10:03:00.000", ..Default::default() },
    )
    .await;

    let (_, _, cuerpo) = pedir(&app, "GET", "/api/auditoria?tipo=saldo", Some(&cookie_rrhh), None).await;
    assert_eq!(ids(&cuerpo), vec![normal]);
    assert_eq!(cuerpo["total"], 1);

    let ruta = format!("/api/auditoria?persona_id={admin}");
    let (estado, _, cuerpo) = pedir(&app, "GET", &ruta, Some(&cookie_rrhh), None).await;
    assert_eq!(estado, StatusCode::OK);
    assert!(ids(&cuerpo).is_empty());
    assert_eq!((cuerpo["total"].as_u64(), cuerpo["total_paginas"].as_u64()), (Some(0), Some(1)));

    let (_, _, cuerpo) = pedir(&app, "GET", "/api/auditoria?tipo=saldo", Some(&cookie_admin), None).await;
    assert_eq!(ids(&cuerpo), vec![sobre_el_admin, a_nombre_del_admin, del_admin, normal]);
    assert_eq!(cuerpo["total"], 4);
}

#[sqlx::test(migrations = "./migrations")]
async fn evento_con_formato_del_contrato(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let (_, cookie) = persona_con_sesion(&pool, &app, "rrhh@e.com", Rol::Rrhh, None).await;
    let actor = sujeto(&pool, "actor@e.com", Rol::Rrhh).await;
    let paciente = sujeto(&pool, "paciente@e.com", Rol::Colaborador).await;
    sqlx::query("UPDATE usuarios SET nombre = 'Rosa', apellido = 'Recursos' WHERE id = ?").bind(actor).execute(&pool).await.unwrap();
    sqlx::query("UPDATE usuarios SET nombre = 'Pedro', apellido = 'Paz' WHERE id = ?").bind(paciente).execute(&pool).await.unwrap();
    let completo = insertar(
        &pool,
        Evento {
            usuario_id: Some(actor),
            en_nombre_de: Some(paciente),
            accion: "solicitud_aprobada",
            entidad: "solicitud",
            entidad_id: Some("40".into()),
            creado_en: "2026-12-05 14:22:10.123",
            valor_anterior: Some(json!({"estado": "pendiente_rrhh"})),
            valor_nuevo: Some(json!({"estado": "aprobada"})),
            ip: Some("127.0.0.1"),
        },
    )
    .await;
    let del_sistema = insertar(
        &pool,
        Evento { en_nombre_de: Some(paciente), accion: "algo_nuevo", entidad: "x", creado_en: "2026-12-05 14:00:00.000", ..Default::default() },
    )
    .await;
    let ruta = format!("/api/auditoria?persona_id={paciente}");
    let (estado, _, cuerpo) = pedir(&app, "GET", &ruta, Some(&cookie), None).await;
    assert_eq!(estado, StatusCode::OK);
    assert_eq!(ids(&cuerpo), vec![del_sistema, completo]);
    assert_eq!(
        cuerpo["eventos"][1],
        json!({
            "id": completo,
            "fecha_hora": "2026-12-05T14:22:10.123Z",
            "accion": "solicitud_aprobada", "accion_texto": "Solicitud aprobada", "categoria": "solicitudes",
            "entidad": "solicitud", "entidad_id": "40",
            "actor": {"id": actor, "nombre_completo": "Rosa Recursos", "rol": "rrhh"},
            "en_nombre_de": {"id": paciente, "nombre_completo": "Pedro Paz"},
            "ip": "127.0.0.1",
            "valor_anterior": {"estado": "pendiente_rrhh"}, "valor_nuevo": {"estado": "aprobada"}
        })
    );
    let sistema = &cuerpo["eventos"][0];
    assert!(sistema["actor"].is_null());
    assert_eq!((sistema["categoria"].as_str(), sistema["accion_texto"].as_str()), (Some("otros"), Some("algo_nuevo")));
    assert!(sistema["entidad_id"].is_null() && sistema["ip"].is_null());
    assert!(sistema["valor_anterior"].is_null() && sistema["valor_nuevo"].is_null());
    assert!(sistema["fecha_hora"].as_str().unwrap().ends_with('Z'));
}

#[sqlx::test(migrations = "./migrations")]
async fn personas_para_el_filtro(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let (rrhh, cookie_rrhh) = persona_con_sesion(&pool, &app, "rrhh@e.com", Rol::Rrhh, None).await;
    let (admin, cookie_admin) = persona_con_sesion(&pool, &app, "admin@e.com", Rol::Admin, None).await;
    let inactiva = sujeto(&pool, "inactiva@e.com", Rol::Colaborador).await;
    sqlx::query("UPDATE usuarios SET activo = FALSE WHERE id = ?").bind(inactiva).execute(&pool).await.unwrap();
    for (id, nombre, apellido) in [(rrhh, "Zoe", "Mora"), (admin, "Ada", "Zapata"), (inactiva, "Beto", "Mora")] {
        sqlx::query("UPDATE usuarios SET nombre = ?, apellido = ? WHERE id = ?").bind(nombre).bind(apellido).bind(id).execute(&pool).await.unwrap();
    }
    let (estado, _, cuerpo) = pedir(&app, "GET", "/api/auditoria/personas", Some(&cookie_rrhh), None).await;
    assert_eq!(estado, StatusCode::OK);
    assert_eq!(
        cuerpo,
        json!([
            {"id": inactiva, "nombre_completo": "Beto Mora", "rol": "colaborador"},
            {"id": rrhh, "nombre_completo": "Zoe Mora", "rol": "rrhh"}
        ])
    );
    let (_, _, cuerpo) = pedir(&app, "GET", "/api/auditoria/personas", Some(&cookie_admin), None).await;
    let ids_en_orden: Vec<u64> = cuerpo.as_array().unwrap().iter().map(|p| p["id"].as_u64().unwrap()).collect();
    assert_eq!(ids_en_orden, vec![inactiva, rrhh, admin]);
}

#[sqlx::test(migrations = "./migrations")]
async fn consultar_no_agrega_eventos(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let (_, cookie) = persona_con_sesion(&pool, &app, "rrhh@e.com", Rol::Rrhh, None).await;
    let antes = contar_eventos(&pool).await;
    for ruta in ["/api/auditoria", "/api/auditoria?tipo=sesion&desde=2026-01-01", "/api/auditoria/personas"] {
        let (estado, _, _) = pedir(&app, "GET", ruta, Some(&cookie), None).await;
        assert_eq!(estado, StatusCode::OK);
    }
    assert_eq!(contar_eventos(&pool).await, antes);
}

#[sqlx::test(migrations = "./migrations")]
async fn rrhh_ve_el_login_fallido_de_un_correo_inexistente(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let (_, cookie_rrhh) = persona_con_sesion(&pool, &app, "rrhh@e.com", Rol::Rrhh, None).await;
    persona_con_sesion(&pool, &app, "admin@e.com", Rol::Admin, None).await; // con un Admin presente
    let fallido = insertar(
        &pool,
        Evento { accion: "login_fallido", entidad: "usuario", creado_en: "2026-11-10 10:00:00.000", ..Default::default() },
    )
    .await;
    let (estado, _, cuerpo) = pedir(&app, "GET", "/api/auditoria?tipo=sesion&hasta=2026-11-30", Some(&cookie_rrhh), None).await;
    assert_eq!(estado, StatusCode::OK);
    assert_eq!(ids(&cuerpo), vec![fallido]);
    assert_eq!(cuerpo["total"], 1);
    assert!(cuerpo["eventos"][0]["actor"].is_null());
}

#[sqlx::test(migrations = "./migrations")]
async fn pagina_enorme_da_lista_vacia_sin_fallar(pool: MySqlPool) {
    let app = app_de_prueba(pool.clone()).await;
    let (_, cookie) = persona_con_sesion(&pool, &app, "rrhh@e.com", Rol::Rrhh, None).await;
    let (estado, _, cuerpo) = pedir(&app, "GET", "/api/auditoria?pagina=922337203685477581", Some(&cookie), None).await;
    assert_eq!(estado, StatusCode::OK);
    assert!(ids(&cuerpo).is_empty());
}
