//! Pruebas de la API de horas extra: registro, doble aprobación, desglose por tramos, topes semanales y privacidad.
//! Patrón: pruebas de integración contra MariaDB real (`#[sqlx::test]`) sin red. Los registros son del pasado, con
//! fechas relativas a hoy (laborables y sin feriados, o con los feriados desactivados cuando importa la semana).

mod comun;

use axum::http::StatusCode;
use chrono::Duration;
use gestio_api::catalogos::repo::guardar_recargos;
use gestio_api::fechas::hoy_en_panama;
use gestio_api::horas_extra::ConfiguracionRecargos;
use gestio_api::roles::Rol;
use rust_decimal::Decimal;
use serde_json::{json, Value};
use sqlx::MySqlPool;

use comun::registros::{
    accion_horas_extra, desactivar_feriados, dias_laborables_anteriores, listar_horas_extra, lunes_de_semana_pasada,
    momento_de, registrar_horas_extra, registrar_horas_extra_de_dia, ultimo_dia_laborable,
};
use comun::solicitudes::{departamento, persona_con_sesion, ultimo_evento};
use comun::{app_de_prueba, pedir};

/// Personas de las pruebas: un departamento con supervisor, un colaborador (ambos con salario 880), RRHH y otro
/// departamento con su supervisor.
struct Escenario {
    app: axum::Router,
    dep: u64,
    supervisor: (u64, String),
    rrhh: (u64, String),
    colaborador: (u64, String),
}

/// Arma el escenario base. Con salario 880, lunes a viernes y jornada diurna, la hora vale 5.
async fn escenario(pool: &MySqlPool) -> Escenario {
    let app = app_de_prueba(pool.clone()).await;
    let supervisor = persona_con_sesion(pool, &app, "sup@empresa.com", Rol::Supervisor, None).await;
    let dep = departamento(pool, "Ventas", Some(supervisor.0), 5, 5).await;
    let dep_rrhh = departamento(pool, "Gestion Humana", None, 5, 5).await;
    let rrhh = persona_con_sesion(pool, &app, "rrhh@empresa.com", Rol::Rrhh, Some(dep_rrhh)).await;
    let colaborador = persona_con_sesion(pool, &app, "col@empresa.com", Rol::Colaborador, Some(dep)).await;
    for id in [supervisor.0, colaborador.0] {
        sqlx::query("UPDATE usuarios SET departamento_id = ?, salario_mensual = 880 WHERE id = ?")
            .bind(dep)
            .bind(id)
            .execute(pool)
            .await
            .expect("ubicar y pagar");
    }
    Escenario { app, dep, supervisor, rrhh, colaborador }
}

/// Id del registro devuelto por la API.
fn id_de(registro: &Value) -> u64 {
    registro["id"].as_u64().expect("id del registro")
}

/// Código de error de una respuesta.
fn codigo(json: &Value) -> &str {
    json["error"].as_str().unwrap_or("")
}

/// Ids de los registros de una lista.
fn ids(lista: &Value) -> Vec<u64> {
    lista.as_array().expect("una lista").iter().map(id_de).collect()
}

/// Estado guardado en la base.
async fn estado_en_base(pool: &MySqlPool, id: u64) -> String {
    let (estado,): (String,) = sqlx::query_as("SELECT estado FROM horas_extra WHERE id = ?")
        .bind(id)
        .fetch_one(pool)
        .await
        .expect("estado de las horas extra");
    estado
}

/// Cantidad de tramos guardados de un registro.
async fn tramos_en_base(pool: &MySqlPool, id: u64) -> i64 {
    let (cantidad,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM tramos_horas_extra WHERE horas_extra_id = ?")
        .bind(id)
        .fetch_one(pool)
        .await
        .expect("tramos");
    cantidad
}

/// Los tramos del desglose de un registro.
fn tramos(registro: &Value) -> &Vec<Value> {
    registro["desglose"]["tramos"].as_array().expect("tramos del desglose")
}

/// Horas (texto de la API) de los tramos que pasaron el tope, sumadas.
fn horas_en_exceso(registro: &Value) -> Decimal {
    tramos(registro)
        .iter()
        .filter(|tramo| tramo["excede_tope"] == true)
        .map(|tramo| tramo["horas"].as_str().expect("horas").parse::<Decimal>().expect("decimal"))
        .sum()
}

/// El desglose sin los montos (que dependen del salario y del horario de hoy), para comparar lo congelado.
fn sin_montos(desglose: &Value) -> Value {
    let mut copia = desglose.clone();
    copia.as_object_mut().expect("desglose").remove("total_monto");
    for tramo in copia["tramos"].as_array_mut().expect("tramos") {
        tramo.as_object_mut().expect("tramo").remove("monto");
    }
    copia
}

/// Registra de 17:00 a 20:00 (3 horas) en el día; devuelve el registro creado.
async fn registrar_tres_horas(app: &axum::Router, cookie: &str, dia: chrono::NaiveDate) -> Value {
    let (estado, creada) = registrar_horas_extra_de_dia(app, cookie, dia, "17:00", "20:00").await;
    assert_eq!(estado, StatusCode::CREATED, "{creada}");
    creada
}

/// Registra de 17:00 a 20:00 una persona que va directo a RRHH y RRHH lo confirma; devuelve el registro confirmado.
async fn registrar_y_confirmar(e: &Escenario, cookie: &str, dia: chrono::NaiveDate) -> Value {
    let creada = registrar_tres_horas(&e.app, cookie, dia).await;
    assert_eq!(creada["estado"], "pendiente_rrhh", "{creada}");
    let (estado, confirmada) = accion_horas_extra(&e.app, &e.rrhh.1, id_de(&creada), "confirmar", None).await;
    assert_eq!(estado, StatusCode::OK, "{confirmada}");
    confirmada
}

#[sqlx::test]
async fn flujo_completo_colaborador_supervisor_rrhh(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let dia = ultimo_dia_laborable(&pool).await;
    let cuerpo = json!({"inicio": momento_de(dia, "17:00"), "fin": momento_de(dia, "20:00"), "comentario": "Cierre del mes"});
    let (estado, _, creada) = pedir(&e.app, "POST", "/api/horas-extra", Some(&e.colaborador.1), Some(cuerpo)).await;
    assert_eq!(estado, StatusCode::CREATED);
    assert_eq!(creada["estado"], "pendiente_supervisor");
    assert_eq!(creada["persona"]["id"], e.colaborador.0);
    assert_eq!(creada["departamento"]["nombre"], "Ventas");
    assert_eq!(creada["comentario"], "Cierre del mes");
    assert_eq!(creada["inicio"], format!("{dia}T17:00:00"));
    assert_eq!(creada["fin"], format!("{dia}T20:00:00"));
    assert_eq!(creada["motivo_rechazo"], Value::Null);

    // 17:00-18:00 diurno (x1.25) y 18:00-20:00 nocturno (x1.50), con el valor de la hora en 5.
    let desglose = &creada["desglose"];
    assert_eq!(desglose["total_horas"], "3");
    assert_eq!(desglose["total_monto"], "21.25");
    assert_eq!(desglose["advertencias"], json!([]));
    let partes = tramos(&creada);
    assert_eq!(partes.len(), 2);
    assert_eq!(partes[0]["fecha"], dia.to_string());
    assert_eq!(partes[0]["inicio"], format!("{dia}T17:00:00"));
    assert_eq!(partes[0]["fin"], format!("{dia}T18:00:00"));
    assert_eq!(partes[0]["horas"], "1");
    assert_eq!(partes[0]["periodo"], "diurno");
    assert_eq!(partes[0]["tipo_dia"], "laborable");
    assert_eq!(partes[0]["factor_art33"], "1.25");
    assert_eq!(partes[0]["recargo_dia"], "0");
    assert_eq!(partes[0]["excede_tope"], false);
    assert_eq!(partes[0]["factor_total"], "1.25");
    assert_eq!(partes[0]["monto"], "6.25");
    assert_eq!(partes[1]["horas"], "2");
    assert_eq!(partes[1]["periodo"], "nocturno");
    assert_eq!(partes[1]["factor_total"], "1.5");
    assert_eq!(partes[1]["monto"], "15.00");
    let id = id_de(&creada);

    // El supervisor la ve en su bandeja (con el monto), RRHH todavía no.
    let (_, bandeja) = listar_horas_extra(&e.app, &e.supervisor.1, "bandeja-supervisor").await;
    assert_eq!(ids(&bandeja), vec![id]);
    assert_eq!(bandeja[0]["desglose"]["total_monto"], "21.25");
    let (_, bandeja_rrhh) = listar_horas_extra(&e.app, &e.rrhh.1, "bandeja-rrhh").await;
    assert!(ids(&bandeja_rrhh).is_empty());

    let (estado, aprobada) = accion_horas_extra(&e.app, &e.supervisor.1, id, "aprobar-supervisor", None).await;
    assert_eq!((estado, aprobada["estado"].as_str()), (StatusCode::OK, Some("pendiente_rrhh")));
    let (_, bandeja) = listar_horas_extra(&e.app, &e.supervisor.1, "bandeja-supervisor").await;
    assert!(ids(&bandeja).is_empty());
    let (_, bandeja_rrhh) = listar_horas_extra(&e.app, &e.rrhh.1, "bandeja-rrhh").await;
    assert_eq!(ids(&bandeja_rrhh), vec![id]);

    let (estado, confirmada) = accion_horas_extra(&e.app, &e.rrhh.1, id, "confirmar", None).await;
    assert_eq!((estado, confirmada["estado"].as_str()), (StatusCode::OK, Some("confirmada")));
    // Al confirmar se congelan los tramos y el desglose se ve igual que cuando estaba pendiente.
    assert_eq!(confirmada["desglose"], creada["desglose"]);
    assert_eq!(tramos_en_base(&pool, id).await, 2);
    let (_, mias) = listar_horas_extra(&e.app, &e.colaborador.1, "mias").await;
    assert_eq!(mias[0]["estado"], "confirmada");
    assert_eq!(mias[0]["desglose"], creada["desglose"]);
}

#[sqlx::test]
async fn supervisor_va_directo_a_rrhh(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let dia = ultimo_dia_laborable(&pool).await;
    let creada = registrar_tres_horas(&e.app, &e.supervisor.1, dia).await;
    assert_eq!(creada["estado"], "pendiente_rrhh");
    let id = id_de(&creada);
    let (_, bandeja) = listar_horas_extra(&e.app, &e.supervisor.1, "bandeja-supervisor").await;
    assert!(ids(&bandeja).is_empty(), "lo propio no está en su bandeja");
    let (_, bandeja_rrhh) = listar_horas_extra(&e.app, &e.rrhh.1, "bandeja-rrhh").await;
    assert_eq!(ids(&bandeja_rrhh), vec![id]);
    let (estado, confirmada) = accion_horas_extra(&e.app, &e.rrhh.1, id, "confirmar", None).await;
    assert_eq!((estado, confirmada["estado"].as_str()), (StatusCode::OK, Some("confirmada")));
}

#[sqlx::test]
async fn departamento_sin_supervisor_va_a_rrhh(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let huerfano = departamento(&pool, "Soporte", None, 5, 5).await;
    let persona = persona_con_sesion(&pool, &e.app, "soporte@empresa.com", Rol::Colaborador, Some(huerfano)).await;
    let dia = ultimo_dia_laborable(&pool).await;
    let creada = registrar_tres_horas(&e.app, &persona.1, dia).await;
    assert_eq!(creada["estado"], "pendiente_rrhh");
    // Sin salario, el monto no se calcula.
    assert_eq!(creada["desglose"]["total_monto"], Value::Null);
    assert_eq!(tramos(&creada)[0]["monto"], Value::Null);
    let (estado, confirmada) = accion_horas_extra(&e.app, &e.rrhh.1, id_de(&creada), "confirmar", None).await;
    assert_eq!((estado, confirmada["estado"].as_str()), (StatusCode::OK, Some("confirmada")));
    assert_eq!(confirmada["desglose"]["total_monto"], Value::Null);
    assert_eq!(tramos(&confirmada)[1]["monto"], Value::Null);
    assert_eq!(confirmada["desglose"]["total_horas"], "3");
}

#[sqlx::test]
async fn queda_sin_supervisor_despues_y_rrhh_lo_confirma(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let dias = dias_laborables_anteriores(&pool, 2).await;
    let primera = registrar_tres_horas(&e.app, &e.colaborador.1, dias[0]).await;
    let segunda = registrar_tres_horas(&e.app, &e.colaborador.1, dias[1]).await;
    let (primera, segunda) = (id_de(&primera), id_de(&segunda));
    // Con otro supervisor presente, RRHH no se salta su nivel: ni confirma ni rechaza.
    let (estado, error) = accion_horas_extra(&e.app, &e.rrhh.1, primera, "confirmar", None).await;
    assert_eq!((estado, codigo(&error)), (StatusCode::CONFLICT, "transicion_invalida"));
    let (estado, error) =
        accion_horas_extra(&e.app, &e.rrhh.1, primera, "rechazar", Some(json!({"motivo": "No aplica"}))).await;
    assert_eq!((estado, codigo(&error)), (StatusCode::CONFLICT, "transicion_invalida"));
    let (_, bandeja_rrhh) = listar_horas_extra(&e.app, &e.rrhh.1, "bandeja-rrhh").await;
    assert!(ids(&bandeja_rrhh).is_empty());

    sqlx::query("UPDATE departamentos SET supervisor_id = NULL WHERE id = ?").bind(e.dep).execute(&pool).await.expect("quitar");
    let (_, bandeja_rrhh) = listar_horas_extra(&e.app, &e.rrhh.1, "bandeja-rrhh").await;
    assert_eq!(ids(&bandeja_rrhh), vec![primera, segunda]);
    let (estado, confirmada) = accion_horas_extra(&e.app, &e.rrhh.1, primera, "confirmar", None).await;
    assert_eq!((estado, confirmada["estado"].as_str()), (StatusCode::OK, Some("confirmada")));
    let (estado, rechazada) =
        accion_horas_extra(&e.app, &e.rrhh.1, segunda, "rechazar", Some(json!({"motivo": "No aplica"}))).await;
    assert_eq!((estado, rechazada["estado"].as_str()), (StatusCode::OK, Some("rechazada")));
}

#[sqlx::test]
async fn rechazo_con_motivo_en_ambos_niveles(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let dias = dias_laborables_anteriores(&pool, 2).await;
    let (primera, segunda) = (
        id_de(&registrar_tres_horas(&e.app, &e.colaborador.1, dias[0]).await),
        id_de(&registrar_tres_horas(&e.app, &e.colaborador.1, dias[1]).await),
    );
    // Sin motivo (ausente o en blanco) no se rechaza.
    for cuerpo in [json!({}), json!({"motivo": "   "})] {
        let (estado, error) = accion_horas_extra(&e.app, &e.supervisor.1, primera, "rechazar", Some(cuerpo)).await;
        assert_eq!((estado, codigo(&error)), (StatusCode::BAD_REQUEST, "motivo_obligatorio"));
    }
    let largo = "x".repeat(301);
    let (estado, error) = accion_horas_extra(&e.app, &e.supervisor.1, primera, "rechazar", Some(json!({"motivo": largo}))).await;
    assert_eq!((estado, codigo(&error)), (StatusCode::BAD_REQUEST, "motivo_obligatorio"));
    assert_eq!(estado_en_base(&pool, primera).await, "pendiente_supervisor");

    // Primer nivel: el supervisor.
    let (estado, rechazada) =
        accion_horas_extra(&e.app, &e.supervisor.1, primera, "rechazar", Some(json!({"motivo": "No estaba autorizado"}))).await;
    assert_eq!(estado, StatusCode::OK);
    assert_eq!(rechazada["estado"], "rechazada");
    assert_eq!(rechazada["motivo_rechazo"], "No estaba autorizado");
    assert_eq!(rechazada["desglose"], Value::Null);
    let (_, mias) = listar_horas_extra(&e.app, &e.colaborador.1, "mias").await;
    let la_rechazada = mias.as_array().unwrap().iter().find(|r| id_de(r) == primera).expect("en mias");
    assert_eq!(la_rechazada["desglose"], Value::Null);

    // Segundo nivel: RRHH, después de que el supervisor aprobó.
    accion_horas_extra(&e.app, &e.supervisor.1, segunda, "aprobar-supervisor", None).await;
    let (estado, error) = accion_horas_extra(&e.app, &e.rrhh.1, segunda, "rechazar", None).await;
    assert_eq!((estado, codigo(&error)), (StatusCode::BAD_REQUEST, "motivo_obligatorio"));
    // El supervisor ya no puede rechazar lo que está en RRHH.
    let (estado, error) =
        accion_horas_extra(&e.app, &e.supervisor.1, segunda, "rechazar", Some(json!({"motivo": "Tarde"}))).await;
    assert_eq!((estado, codigo(&error)), (StatusCode::CONFLICT, "transicion_invalida"));
    let (estado, rechazada) =
        accion_horas_extra(&e.app, &e.rrhh.1, segunda, "rechazar", Some(json!({"motivo": "Sin presupuesto"}))).await;
    assert_eq!((estado, rechazada["estado"].as_str()), (StatusCode::OK, Some("rechazada")));
    assert_eq!(rechazada["motivo_rechazo"], "Sin presupuesto");
    assert_eq!(tramos_en_base(&pool, segunda).await, 0);
}

#[sqlx::test]
async fn supervisor_de_otro_departamento_404(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let otro_supervisor = persona_con_sesion(&pool, &e.app, "sup2@empresa.com", Rol::Supervisor, None).await;
    let otro_dep = departamento(&pool, "Compras", Some(otro_supervisor.0), 5, 5).await;
    sqlx::query("UPDATE usuarios SET departamento_id = ? WHERE id = ?").bind(otro_dep).bind(otro_supervisor.0).execute(&pool).await.expect("ubicar");
    let dia = ultimo_dia_laborable(&pool).await;
    let id = id_de(&registrar_tres_horas(&e.app, &e.colaborador.1, dia).await);

    let (estado, _) = accion_horas_extra(&e.app, &otro_supervisor.1, id, "aprobar-supervisor", None).await;
    assert_eq!(estado, StatusCode::NOT_FOUND);
    let (estado, _) = accion_horas_extra(&e.app, &otro_supervisor.1, id, "rechazar", Some(json!({"motivo": "No"}))).await;
    assert_eq!(estado, StatusCode::NOT_FOUND);
    let (_, bandeja) = listar_horas_extra(&e.app, &otro_supervisor.1, "bandeja-supervisor").await;
    assert!(ids(&bandeja).is_empty());
    // Un registro que no existe también es 404.
    let (estado, _) = accion_horas_extra(&e.app, &e.supervisor.1, 99999, "aprobar-supervisor", None).await;
    assert_eq!(estado, StatusCode::NOT_FOUND);
    assert_eq!(estado_en_base(&pool, id).await, "pendiente_supervisor");
    // Un colaborador no decide nada.
    let (estado, _) = accion_horas_extra(&e.app, &e.colaborador.1, id, "aprobar-supervisor", None).await;
    assert_eq!(estado, StatusCode::FORBIDDEN);
    let (estado, _) = accion_horas_extra(&e.app, &e.supervisor.1, id, "confirmar", None).await;
    assert_eq!(estado, StatusCode::FORBIDDEN);
}

#[sqlx::test]
async fn nadie_decide_lo_propio(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let dias = dias_laborables_anteriores(&pool, 3).await;
    let motivo = Some(json!({"motivo": "Propio"}));
    // Un supervisor no decide sus propias horas.
    let del_supervisor = id_de(&registrar_tres_horas(&e.app, &e.supervisor.1, dias[0]).await);
    for accion in ["aprobar-supervisor", "rechazar"] {
        let (estado, error) = accion_horas_extra(&e.app, &e.supervisor.1, del_supervisor, accion, motivo.clone()).await;
        assert_eq!((estado, codigo(&error)), (StatusCode::CONFLICT, "registro_propio"), "{accion}");
    }

    // Un colaborador con horas pendientes que pasa a RRHH tampoco: otra persona de RRHH debe decidir.
    let colaborador = id_de(&registrar_tres_horas(&e.app, &e.colaborador.1, dias[1]).await);
    sqlx::query("UPDATE usuarios SET rol = 'rrhh' WHERE id = ?").bind(e.colaborador.0).execute(&pool).await.expect("a RRHH");
    for accion in ["confirmar", "rechazar"] {
        let (estado, error) = accion_horas_extra(&e.app, &e.colaborador.1, colaborador, accion, motivo.clone()).await;
        assert_eq!((estado, codigo(&error)), (StatusCode::CONFLICT, "registro_propio"), "{accion}");
    }
    sqlx::query("UPDATE usuarios SET rol = 'colaborador' WHERE id = ?").bind(e.colaborador.0).execute(&pool).await.expect("de vuelta");

    // Un colaborador que pasa a supervisor de su departamento: no decide lo suyo, y no queda atascado (RRHH lo ve).
    let otro = persona_con_sesion(&pool, &e.app, "otro@empresa.com", Rol::Colaborador, Some(e.dep)).await;
    let del_otro = id_de(&registrar_tres_horas(&e.app, &otro.1, dias[2]).await);
    sqlx::query("UPDATE usuarios SET rol = 'supervisor' WHERE id = ?").bind(otro.0).execute(&pool).await.expect("a supervisor");
    sqlx::query("UPDATE departamentos SET supervisor_id = ? WHERE id = ?").bind(otro.0).bind(e.dep).execute(&pool).await.expect("supervisa");
    for accion in ["aprobar-supervisor", "rechazar"] {
        let (estado, error) = accion_horas_extra(&e.app, &otro.1, del_otro, accion, motivo.clone()).await;
        assert_eq!((estado, codigo(&error)), (StatusCode::CONFLICT, "registro_propio"), "{accion}");
    }
    let (_, bandeja) = listar_horas_extra(&e.app, &otro.1, "bandeja-supervisor").await;
    assert!(!ids(&bandeja).contains(&del_otro), "lo propio no está en su bandeja");
    let (_, bandeja_rrhh) = listar_horas_extra(&e.app, &e.rrhh.1, "bandeja-rrhh").await;
    assert!(ids(&bandeja_rrhh).contains(&del_otro));
    let (estado, confirmada) = accion_horas_extra(&e.app, &e.rrhh.1, del_otro, "confirmar", None).await;
    assert_eq!((estado, confirmada["estado"].as_str()), (StatusCode::OK, Some("confirmada")));
}

#[sqlx::test]
async fn rrhh_gerencia_y_admin_no_registran(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let gerencia = persona_con_sesion(&pool, &e.app, "ger@empresa.com", Rol::Gerencia, Some(e.dep)).await;
    let admin = persona_con_sesion(&pool, &e.app, "adm@empresa.com", Rol::Admin, Some(e.dep)).await;
    let dia = ultimo_dia_laborable(&pool).await;
    for cookie in [&e.rrhh.1, &gerencia.1, &admin.1] {
        let (estado, _) = registrar_horas_extra_de_dia(&e.app, cookie, dia, "17:00", "20:00").await;
        assert_eq!(estado, StatusCode::FORBIDDEN);
    }
    let (estado, _) = listar_horas_extra(&e.app, &gerencia.1, "mias").await;
    assert_eq!(estado, StatusCode::FORBIDDEN);
    let (estado, _) = listar_horas_extra(&e.app, &e.colaborador.1, "bandeja-supervisor").await;
    assert_eq!(estado, StatusCode::FORBIDDEN);
    let (estado, _) = listar_horas_extra(&e.app, &e.supervisor.1, "bandeja-rrhh").await;
    assert_eq!(estado, StatusCode::FORBIDDEN);
    let (estado, _, _) = pedir(&e.app, "GET", "/api/horas-extra/mias", None, None).await;
    assert_eq!(estado, StatusCode::UNAUTHORIZED);
}

#[sqlx::test]
async fn dentro_del_horario_400(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let dia = ultimo_dia_laborable(&pool).await;
    let (estado, error) = registrar_horas_extra_de_dia(&e.app, &e.colaborador.1, dia, "16:00", "18:00").await;
    assert_eq!((estado, codigo(&error)), (StatusCode::BAD_REQUEST, "horas_extra_dentro_del_horario"));
    let (estado, error) = registrar_horas_extra_de_dia(&e.app, &e.colaborador.1, dia, "07:00", "09:00").await;
    assert_eq!((estado, codigo(&error)), (StatusCode::BAD_REQUEST, "horas_extra_dentro_del_horario"));
    // Pegado al horario, sin entrar en él, sí.
    let (estado, _) = registrar_horas_extra_de_dia(&e.app, &e.colaborador.1, dia, "17:00", "18:00").await;
    assert_eq!(estado, StatusCode::CREATED);
}

#[sqlx::test]
async fn feriado_dentro_del_horario_pasa(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let dia = ultimo_dia_laborable(&pool).await;
    sqlx::query("INSERT INTO feriados (fecha, nombre, activo, precargado, creado_en, actualizado_en) VALUES (?, 'Prueba', TRUE, FALSE, UTC_TIMESTAMP(3), UTC_TIMESTAMP(3))")
        .bind(dia)
        .execute(&pool)
        .await
        .expect("feriado de prueba");
    let (estado, creada) = registrar_horas_extra_de_dia(&e.app, &e.colaborador.1, dia, "10:00", "12:00").await;
    assert_eq!(estado, StatusCode::CREATED, "{creada}");
    let tramo = &tramos(&creada)[0];
    assert_eq!(tramo["tipo_dia"], "feriado");
    assert_eq!(tramo["recargo_dia"], "1.5");
    // 1.25 x (1 + 1.5) = 3.125, a 5 por hora y 2 horas.
    assert_eq!(tramo["factor_total"], "3.125");
    assert_eq!(creada["desglose"]["total_monto"], "31.25");
}

#[sqlx::test]
async fn futuro_muy_antiguo_y_otros_datos_invalidos_400(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let hoy = hoy_en_panama();
    let dia = ultimo_dia_laborable(&pool).await;
    let mut intentos: Vec<(String, String, &str)> = vec![
        (momento_de(hoy + Duration::days(1), "17:00"), momento_de(hoy + Duration::days(1), "19:00"), "fecha_futura"),
        (momento_de(hoy - Duration::days(61), "17:00"), momento_de(hoy - Duration::days(61), "19:00"), "fecha_muy_antigua"),
        (momento_de(dia, "17:15"), momento_de(dia, "19:00"), "horas_extra_bloques_30_min"),
        (momento_de(dia, "19:00"), momento_de(dia, "17:00"), "horas_extra_rango_invalido"),
        ("ayer por la tarde".into(), momento_de(dia, "19:00"), "momento_invalido"),
    ];
    for (inicio, fin, esperado) in intentos.drain(..) {
        let (estado, error) = registrar_horas_extra(&e.app, &e.colaborador.1, &inicio, &fin).await;
        assert_eq!((estado, codigo(&error)), (StatusCode::BAD_REQUEST, esperado), "{inicio} a {fin}");
    }
    // Se acepta con o sin segundos.
    let (estado, _) = registrar_horas_extra(&e.app, &e.colaborador.1, &format!("{dia}T17:00:00"), &format!("{dia}T18:00:00")).await;
    assert_eq!(estado, StatusCode::CREATED);

    let largo = "x".repeat(301);
    let cuerpo = json!({"inicio": momento_de(dia, "18:00"), "fin": momento_de(dia, "19:00"), "comentario": largo});
    let (estado, _, error) = pedir(&e.app, "POST", "/api/horas-extra", Some(&e.colaborador.1), Some(cuerpo)).await;
    assert_eq!((estado, codigo(&error)), (StatusCode::BAD_REQUEST, "comentario_invalido"));

    // Antes de la fecha de ingreso.
    sqlx::query("UPDATE usuarios SET fecha_ingreso = ? WHERE id = ?").bind(hoy).bind(e.supervisor.0).execute(&pool).await.expect("ingreso");
    let (estado, error) = registrar_horas_extra_de_dia(&e.app, &e.supervisor.1, dia, "17:00", "18:00").await;
    assert_eq!((estado, codigo(&error)), (StatusCode::BAD_REQUEST, "antes_del_ingreso"));

    // Sin departamento y sin horario.
    let sin_dep = persona_con_sesion(&pool, &e.app, "sindep@empresa.com", Rol::Colaborador, None).await;
    let (estado, error) = registrar_horas_extra_de_dia(&e.app, &sin_dep.1, dia, "17:00", "18:00").await;
    assert_eq!((estado, codigo(&error)), (StatusCode::BAD_REQUEST, "sin_departamento"));
    let sin_horario = departamento(&pool, "Sin horario", None, 5, 5).await;
    sqlx::query("DELETE FROM horarios_base WHERE departamento_id = ?").bind(sin_horario).execute(&pool).await.expect("sin horario");
    let persona = persona_con_sesion(&pool, &e.app, "sinhor@empresa.com", Rol::Colaborador, Some(sin_horario)).await;
    let (estado, error) = registrar_horas_extra_de_dia(&e.app, &persona.1, dia, "17:00", "18:00").await;
    assert_eq!((estado, codigo(&error)), (StatusCode::BAD_REQUEST, "sin_horario"));
}

#[sqlx::test]
async fn superpuestas_409_y_borde_pasa(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let dia = ultimo_dia_laborable(&pool).await;
    let (estado, primera) = registrar_horas_extra_de_dia(&e.app, &e.colaborador.1, dia, "17:00", "19:00").await;
    assert_eq!(estado, StatusCode::CREATED);
    for (desde, hasta) in [("18:00", "20:00"), ("17:00", "19:00"), ("17:30", "18:00")] {
        let (estado, error) = registrar_horas_extra_de_dia(&e.app, &e.colaborador.1, dia, desde, hasta).await;
        assert_eq!((estado, codigo(&error)), (StatusCode::CONFLICT, "horas_extra_superpuestas"), "{desde}-{hasta}");
    }
    // Tocarse en el borde se permite; otra persona puede registrar lo mismo.
    let (estado, _) = registrar_horas_extra_de_dia(&e.app, &e.colaborador.1, dia, "19:00", "20:00").await;
    assert_eq!(estado, StatusCode::CREATED);
    let (estado, _) = registrar_horas_extra_de_dia(&e.app, &e.supervisor.1, dia, "17:00", "19:00").await;
    assert_eq!(estado, StatusCode::CREATED);
    // Una rechazada ya no estorba.
    accion_horas_extra(&e.app, &e.supervisor.1, id_de(&primera), "rechazar", Some(json!({"motivo": "Error"}))).await;
    let (estado, _) = registrar_horas_extra_de_dia(&e.app, &e.colaborador.1, dia, "17:00", "19:00").await;
    assert_eq!(estado, StatusCode::CREATED);
}

#[sqlx::test]
async fn dos_superpuestas_a_la_vez_solo_entra_una(pool: MySqlPool) {
    let e = escenario(&pool).await;
    for dia in dias_laborables_anteriores(&pool, 5).await {
        let ((estado_a, _), (estado_b, _)) = tokio::join!(
            registrar_horas_extra_de_dia(&e.app, &e.colaborador.1, dia, "17:00", "19:00"),
            registrar_horas_extra_de_dia(&e.app, &e.colaborador.1, dia, "18:00", "20:00"),
        );
        let mut estados = [estado_a, estado_b];
        estados.sort();
        assert_eq!(estados, [StatusCode::CREATED, StatusCode::CONFLICT], "día {dia}");
    }
}

#[sqlx::test]
async fn cruza_medianoche_parte_por_fecha(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let dia = dias_laborables_anteriores(&pool, 3).await[0];
    let siguiente = dia + Duration::days(1);
    let (estado, creada) =
        registrar_horas_extra(&e.app, &e.colaborador.1, &momento_de(dia, "22:00"), &momento_de(siguiente, "02:00")).await;
    assert_eq!(estado, StatusCode::CREATED, "{creada}");
    let partes = tramos(&creada);
    assert_eq!(partes.len(), 2);
    assert_eq!((partes[0]["fecha"].as_str(), partes[1]["fecha"].as_str()), (Some(dia.to_string().as_str()), Some(siguiente.to_string().as_str())));
    assert_eq!((partes[0]["horas"].as_str(), partes[1]["horas"].as_str()), (Some("2"), Some("2")));
    assert_eq!(partes[0]["periodo"], "nocturno");
    assert_eq!(partes[1]["periodo"], "nocturno");
    assert_eq!(creada["desglose"]["total_horas"], "4");
}

#[sqlx::test]
async fn tope_semanal_cuenta_lo_confirmado(pool: MySqlPool) {
    let e = escenario(&pool).await;
    desactivar_feriados(&pool).await;
    let lunes = lunes_de_semana_pasada(1);
    for desplazamiento in 0..3 {
        let confirmada = registrar_y_confirmar(&e, &e.supervisor.1, lunes + Duration::days(desplazamiento)).await;
        assert_eq!(horas_en_exceso(&confirmada), Decimal::ZERO);
    }
    // 9 horas confirmadas en la semana: la siguiente hora ya pasa el tope y lleva el recargo adicional (x1.75).
    let jueves = lunes + Duration::days(3);
    let (estado, pendiente) = registrar_horas_extra_de_dia(&e.app, &e.supervisor.1, jueves, "17:00", "18:00").await;
    assert_eq!(estado, StatusCode::CREATED, "{pendiente}");
    assert_eq!(tramos(&pendiente)[0]["excede_tope"], true);
    assert_eq!(tramos(&pendiente)[0]["factor_total"], "2.1875");
    assert_eq!(pendiente["desglose"]["total_monto"], "10.94");
    assert_eq!(pendiente["desglose"]["advertencias"].as_array().unwrap().len(), 1);
    let (estado, confirmada) = accion_horas_extra(&e.app, &e.rrhh.1, id_de(&pendiente), "confirmar", None).await;
    assert_eq!(estado, StatusCode::OK);
    assert_eq!(confirmada["desglose"], pendiente["desglose"]);
    let (factor,): (Decimal,) = sqlx::query_as("SELECT factor_total FROM tramos_horas_extra WHERE horas_extra_id = ?")
        .bind(id_de(&confirmada))
        .fetch_one(&pool)
        .await
        .expect("factor guardado");
    assert_eq!(factor.normalize().to_string(), "2.1875");
    // Otra semana no se ve afectada.
    let (estado, otra) = registrar_horas_extra_de_dia(&e.app, &e.supervisor.1, lunes - Duration::days(4), "17:00", "18:00").await;
    assert_eq!(estado, StatusCode::CREATED);
    assert_eq!(horas_en_exceso(&otra), Decimal::ZERO);
}

#[sqlx::test]
async fn rechazadas_y_pendientes_no_cuentan_en_el_tope(pool: MySqlPool) {
    let e = escenario(&pool).await;
    desactivar_feriados(&pool).await;
    let lunes = lunes_de_semana_pasada(1);
    registrar_y_confirmar(&e, &e.supervisor.1, lunes).await;
    registrar_y_confirmar(&e, &e.supervisor.1, lunes + Duration::days(1)).await;
    // El miércoles queda pendiente y luego se rechaza; el jueves se pide mientras tanto.
    let miercoles = registrar_tres_horas(&e.app, &e.supervisor.1, lunes + Duration::days(2)).await;
    let jueves = registrar_tres_horas(&e.app, &e.supervisor.1, lunes + Duration::days(3)).await;
    assert_eq!(horas_en_exceso(&jueves), Decimal::ZERO, "lo pendiente no cuenta");
    let (estado, _) =
        accion_horas_extra(&e.app, &e.rrhh.1, id_de(&miercoles), "rechazar", Some(json!({"motivo": "No se hizo"}))).await;
    assert_eq!(estado, StatusCode::OK);
    let (estado, confirmada) = accion_horas_extra(&e.app, &e.rrhh.1, id_de(&jueves), "confirmar", None).await;
    assert_eq!(estado, StatusCode::OK);
    assert_eq!(horas_en_exceso(&confirmada), Decimal::ZERO, "lo rechazado no cuenta");
    assert_eq!(confirmada["desglose"]["total_horas"], "3");
}

#[sqlx::test]
async fn dos_confirmaciones_a_la_vez_cuentan_ambas(pool: MySqlPool) {
    let e = escenario(&pool).await;
    desactivar_feriados(&pool).await;
    for semana in 1..=5 {
        let lunes = lunes_de_semana_pasada(semana);
        registrar_y_confirmar(&e, &e.supervisor.1, lunes).await;
        registrar_y_confirmar(&e, &e.supervisor.1, lunes + Duration::days(1)).await;
        // Con 6 horas confirmadas, dos de 3 horas confirmadas a la vez suman 12: tienen que pasar 3 del tope.
        let a = id_de(&registrar_tres_horas(&e.app, &e.supervisor.1, lunes + Duration::days(2)).await);
        let b = id_de(&registrar_tres_horas(&e.app, &e.supervisor.1, lunes + Duration::days(3)).await);
        let ((estado_a, confirmada_a), (estado_b, confirmada_b)) = tokio::join!(
            accion_horas_extra(&e.app, &e.rrhh.1, a, "confirmar", None),
            accion_horas_extra(&e.app, &e.rrhh.1, b, "confirmar", None),
        );
        assert_eq!((estado_a, estado_b), (StatusCode::OK, StatusCode::OK), "semana {semana}");
        assert_eq!(horas_en_exceso(&confirmada_a) + horas_en_exceso(&confirmada_b), Decimal::from(3), "semana {semana}");
    }
}

#[sqlx::test]
async fn confirmada_no_cambia_con_los_recargos_ni_el_horario(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let dias = dias_laborables_anteriores(&pool, 2).await;
    let (estado, pendiente_a) = registrar_horas_extra_de_dia(&e.app, &e.supervisor.1, dias[0], "17:00", "18:00").await;
    assert_eq!(estado, StatusCode::CREATED);
    let (_, pendiente_b) = registrar_horas_extra_de_dia(&e.app, &e.supervisor.1, dias[1], "17:00", "18:00").await;
    let (_, confirmada) = accion_horas_extra(&e.app, &e.rrhh.1, id_de(&pendiente_a), "confirmar", None).await;
    assert_eq!(tramos(&confirmada)[0]["factor_total"], "1.25");

    // RRHH sube el recargo y el departamento cambia de horario desde la fecha del registro confirmado.
    let config = ConfiguracionRecargos { diurna_periodo_diurno: Decimal::from(2), ..Default::default() };
    guardar_recargos(&mut pool.acquire().await.expect("conexión"), &config).await.expect("guardar recargos");
    sqlx::query(
        "INSERT INTO horarios_base (departamento_id, vigente_desde, dias_laborables, hora_entrada, hora_salida, \
         almuerzo_minutos, creado_en) VALUES (?, ?, 'lun,mar,mie,jue,vie,sab', '07:00', '15:00', 60, UTC_TIMESTAMP(3))",
    )
    .bind(e.dep)
    .bind(dias[0])
    .execute(&pool)
    .await
    .expect("nuevo horario");

    let (_, mias) = listar_horas_extra(&e.app, &e.supervisor.1, "mias").await;
    let lista = mias.as_array().unwrap();
    let confirmada_ahora = lista.iter().find(|r| id_de(r) == id_de(&pendiente_a)).expect("la confirmada");
    // Lo congelado (horas, factores y tramos) no cambia; el monto sí sigue al valor de la hora del horario de esa fecha.
    assert_eq!(sin_montos(&confirmada_ahora["desglose"]), sin_montos(&confirmada["desglose"]));
    assert_eq!(tramos(confirmada_ahora)[0]["factor_total"], "1.25");
    // La que seguía pendiente se calcula con lo vigente.
    let pendiente_ahora = lista.iter().find(|r| id_de(r) == id_de(&pendiente_b)).expect("la pendiente");
    assert_eq!(tramos(pendiente_ahora)[0]["factor_total"], "2");
    assert_ne!(pendiente_ahora["desglose"], pendiente_b["desglose"]);
}

#[sqlx::test]
async fn sin_salario_monto_null(pool: MySqlPool) {
    let e = escenario(&pool).await;
    sqlx::query("UPDATE usuarios SET salario_mensual = NULL WHERE id = ?").bind(e.supervisor.0).execute(&pool).await.expect("sin salario");
    let dia = ultimo_dia_laborable(&pool).await;
    let creada = registrar_tres_horas(&e.app, &e.supervisor.1, dia).await;
    assert_eq!(creada["desglose"]["total_monto"], Value::Null);
    assert!(tramos(&creada).iter().all(|tramo| tramo["monto"].is_null()));
    assert_eq!(creada["desglose"]["total_horas"], "3");
    let (_, bandeja) = listar_horas_extra(&e.app, &e.rrhh.1, "bandeja-rrhh").await;
    assert_eq!(bandeja[0]["desglose"]["total_monto"], Value::Null);
    // Cuando le ponen salario, el monto aparece con el salario actual.
    sqlx::query("UPDATE usuarios SET salario_mensual = 880 WHERE id = ?").bind(e.supervisor.0).execute(&pool).await.expect("con salario");
    let (_, confirmada) = accion_horas_extra(&e.app, &e.rrhh.1, id_de(&creada), "confirmar", None).await;
    assert_eq!(confirmada["desglose"]["total_monto"], "21.25");
}

#[sqlx::test]
async fn mudarse_conserva_el_departamento_del_registro(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let supervisor_b = persona_con_sesion(&pool, &e.app, "supb@empresa.com", Rol::Supervisor, None).await;
    let dep_b = departamento(&pool, "Compras", Some(supervisor_b.0), 5, 5).await;
    let dias = dias_laborables_anteriores(&pool, 2).await;
    let id = id_de(&registrar_tres_horas(&e.app, &e.colaborador.1, dias[0]).await);
    sqlx::query("UPDATE usuarios SET departamento_id = ? WHERE id = ?").bind(dep_b).bind(e.colaborador.0).execute(&pool).await.expect("mudarse");

    // Sigue siendo del departamento donde ocurrió: decide el supervisor de Ventas, no el de Compras.
    let (_, bandeja_b) = listar_horas_extra(&e.app, &supervisor_b.1, "bandeja-supervisor").await;
    assert!(ids(&bandeja_b).is_empty());
    let (estado, _) = accion_horas_extra(&e.app, &supervisor_b.1, id, "aprobar-supervisor", None).await;
    assert_eq!(estado, StatusCode::NOT_FOUND);
    let (_, bandeja) = listar_horas_extra(&e.app, &e.supervisor.1, "bandeja-supervisor").await;
    assert_eq!(ids(&bandeja), vec![id]);
    let (estado, aprobada) = accion_horas_extra(&e.app, &e.supervisor.1, id, "aprobar-supervisor", None).await;
    assert_eq!(estado, StatusCode::OK);
    assert_eq!(aprobada["departamento"]["nombre"], "Ventas");
    // Lo nuevo nace en el departamento actual.
    let nueva = registrar_tres_horas(&e.app, &e.colaborador.1, dias[1]).await;
    assert_eq!(nueva["departamento"]["nombre"], "Compras");
    assert_eq!(nueva["estado"], "pendiente_supervisor");
}

#[sqlx::test]
async fn mias_solo_las_propias_y_mas_recientes_primero(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let dias = dias_laborables_anteriores(&pool, 2).await;
    let antigua = id_de(&registrar_tres_horas(&e.app, &e.colaborador.1, dias[0]).await);
    let reciente = id_de(&registrar_tres_horas(&e.app, &e.colaborador.1, dias[1]).await);
    let del_supervisor = id_de(&registrar_tres_horas(&e.app, &e.supervisor.1, dias[0]).await);
    let (estado, mias) = listar_horas_extra(&e.app, &e.colaborador.1, "mias").await;
    assert_eq!(estado, StatusCode::OK);
    assert_eq!(ids(&mias), vec![reciente, antigua]);
    let (_, mias_supervisor) = listar_horas_extra(&e.app, &e.supervisor.1, "mias").await;
    assert_eq!(ids(&mias_supervisor), vec![del_supervisor]);
    let (_, mias_rrhh) = listar_horas_extra(&e.app, &e.rrhh.1, "mias").await;
    assert!(ids(&mias_rrhh).is_empty());
    // El colaborador no ve lo del supervisor en ninguna bandeja.
    let (_, bandeja) = listar_horas_extra(&e.app, &e.supervisor.1, "bandeja-supervisor").await;
    assert_eq!(ids(&bandeja), vec![reciente, antigua].into_iter().rev().collect::<Vec<_>>());
}

#[sqlx::test]
async fn confirmada_dos_veces_409(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let dia = ultimo_dia_laborable(&pool).await;
    let id = id_de(&registrar_tres_horas(&e.app, &e.supervisor.1, dia).await);
    let (estado, _) = accion_horas_extra(&e.app, &e.rrhh.1, id, "confirmar", None).await;
    assert_eq!(estado, StatusCode::OK);
    for (cookie, accion, cuerpo) in [
        (&e.rrhh.1, "confirmar", None),
        (&e.rrhh.1, "rechazar", Some(json!({"motivo": "Tarde"}))),
        (&e.supervisor.1, "aprobar-supervisor", None),
    ] {
        let (estado, error) = accion_horas_extra(&e.app, cookie, id, accion, cuerpo).await;
        let esperado = if accion == "aprobar-supervisor" { "registro_propio" } else { "transicion_invalida" };
        assert_eq!((estado, codigo(&error)), (StatusCode::CONFLICT, esperado), "{accion}");
    }
    assert_eq!(tramos_en_base(&pool, id).await, 2, "los tramos no se duplican");
    // Una rechazada tampoco se confirma.
    let otro_dia = dias_laborables_anteriores(&pool, 2).await[0];
    let rechazada = id_de(&registrar_tres_horas(&e.app, &e.colaborador.1, otro_dia).await);
    accion_horas_extra(&e.app, &e.supervisor.1, rechazada, "rechazar", Some(json!({"motivo": "No"}))).await;
    let (estado, error) = accion_horas_extra(&e.app, &e.rrhh.1, rechazada, "confirmar", None).await;
    assert_eq!((estado, codigo(&error)), (StatusCode::CONFLICT, "transicion_invalida"));
}

#[sqlx::test]
async fn persona_inactiva_aun_se_decide(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let dias = dias_laborables_anteriores(&pool, 2).await;
    let primera = id_de(&registrar_tres_horas(&e.app, &e.colaborador.1, dias[0]).await);
    let segunda = id_de(&registrar_tres_horas(&e.app, &e.colaborador.1, dias[1]).await);
    sqlx::query("UPDATE usuarios SET activo = FALSE WHERE id = ?").bind(e.colaborador.0).execute(&pool).await.expect("inactivar");
    let (estado, _) = accion_horas_extra(&e.app, &e.supervisor.1, primera, "aprobar-supervisor", None).await;
    assert_eq!(estado, StatusCode::OK);
    let (estado, confirmada) = accion_horas_extra(&e.app, &e.rrhh.1, primera, "confirmar", None).await;
    assert_eq!((estado, confirmada["estado"].as_str()), (StatusCode::OK, Some("confirmada")));
    let (estado, rechazada) =
        accion_horas_extra(&e.app, &e.supervisor.1, segunda, "rechazar", Some(json!({"motivo": "Ya no trabaja"}))).await;
    assert_eq!((estado, rechazada["estado"].as_str()), (StatusCode::OK, Some("rechazada")));
}

#[sqlx::test]
async fn cada_paso_se_audita(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let dias = dias_laborables_anteriores(&pool, 2).await;
    let id = id_de(&registrar_tres_horas(&e.app, &e.colaborador.1, dias[0]).await);
    let (nuevo, actor) = ultimo_evento(&pool, "horas_extra_registradas").await;
    let nuevo = nuevo.unwrap();
    assert_eq!((actor, nuevo["estado"].as_str()), (Some(e.colaborador.0), Some("pendiente_supervisor")));
    assert_eq!(nuevo["persona_id"], e.colaborador.0);
    assert_eq!(nuevo["departamento_id"], e.dep);

    accion_horas_extra(&e.app, &e.supervisor.1, id, "aprobar-supervisor", None).await;
    let (nuevo, actor) = ultimo_evento(&pool, "horas_extra_aprobadas_supervisor").await;
    assert_eq!((actor, nuevo.unwrap()["estado"].as_str().map(str::to_string)), (Some(e.supervisor.0), Some("pendiente_rrhh".into())));

    accion_horas_extra(&e.app, &e.rrhh.1, id, "confirmar", None).await;
    let (nuevo, actor) = ultimo_evento(&pool, "horas_extra_confirmadas").await;
    let nuevo = nuevo.unwrap();
    assert_eq!((actor, nuevo["estado"].as_str()), (Some(e.rrhh.0), Some("confirmada")));
    assert_eq!(nuevo["total_horas"], "3");

    let otro = id_de(&registrar_tres_horas(&e.app, &e.colaborador.1, dias[1]).await);
    accion_horas_extra(&e.app, &e.supervisor.1, otro, "rechazar", Some(json!({"motivo": "No aplica"}))).await;
    let (nuevo, actor) = ultimo_evento(&pool, "horas_extra_rechazadas").await;
    let nuevo = nuevo.unwrap();
    assert_eq!((actor, nuevo["estado"].as_str(), nuevo["motivo"].as_str()), (Some(e.supervisor.0), Some("rechazada"), Some("No aplica")));

    let (entidades,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM auditoria WHERE entidad = 'horas_extra' AND accion LIKE 'horas_extra_%'")
        .fetch_one(&pool)
        .await
        .expect("auditoría");
    assert_eq!(entidades, 5);
    // Un intento rechazado no deja rastro de cambio de estado.
    let (estado, _) = accion_horas_extra(&e.app, &e.rrhh.1, id, "confirmar", None).await;
    assert_eq!(estado, StatusCode::CONFLICT);
    let (despues,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM auditoria WHERE entidad = 'horas_extra'").fetch_one(&pool).await.expect("auditoría");
    assert_eq!(despues, 5);
}

/// Hace que el horario del departamento sea 22:00-05:00 hasta el día anterior a `desde`, y `entrada`-`salida` desde `desde`.
async fn cambiar_horario(pool: &MySqlPool, dep: u64, desde: chrono::NaiveDate, antes: (&str, &str), despues: (&str, &str)) {
    sqlx::query("UPDATE horarios_base SET hora_entrada = ?, hora_salida = ? WHERE departamento_id = ?")
        .bind(antes.0)
        .bind(antes.1)
        .bind(dep)
        .execute(pool)
        .await
        .expect("horario de antes");
    sqlx::query(
        "INSERT INTO horarios_base (departamento_id, vigente_desde, dias_laborables, hora_entrada, hora_salida, \
         almuerzo_minutos, creado_en) VALUES (?, ?, 'lun,mar,mie,jue,vie', ?, ?, 60, UTC_TIMESTAMP(3))",
    )
    .bind(dep)
    .bind(desde)
    .bind(despues.0)
    .bind(despues.1)
    .execute(pool)
    .await
    .expect("horario de después");
}

#[sqlx::test]
async fn cambio_de_horario_al_dia_siguiente_se_respeta(pool: MySqlPool) {
    let e = escenario(&pool).await;
    desactivar_feriados(&pool).await;
    // Martes D: 08-17 hasta D y 06-14 desde el miércoles. De D 18:00 a D+1 08:00 pisa el nuevo horario.
    let martes = lunes_de_semana_pasada(1) + Duration::days(1);
    cambiar_horario(&pool, e.dep, martes + Duration::days(1), ("08:00", "17:00"), ("06:00", "14:00")).await;
    let (estado, error) = registrar_horas_extra(
        &e.app,
        &e.colaborador.1,
        &momento_de(martes, "18:00"),
        &momento_de(martes + Duration::days(1), "08:00"),
    )
    .await;
    assert_eq!((estado, codigo(&error)), (StatusCode::BAD_REQUEST, "horas_extra_dentro_del_horario"), "{error}");
}

#[sqlx::test]
async fn turno_nocturno_anterior_al_cambio_bloquea(pool: MySqlPool) {
    let e = escenario(&pool).await;
    desactivar_feriados(&pool).await;
    // Turno 22-05 hasta el martes D y 08-17 desde el miércoles: D+1 de 00:00 a 04:00 está dentro del turno de D.
    let martes = lunes_de_semana_pasada(1) + Duration::days(1);
    let miercoles = martes + Duration::days(1);
    cambiar_horario(&pool, e.dep, miercoles, ("22:00", "05:00"), ("08:00", "17:00")).await;
    let (estado, error) =
        registrar_horas_extra(&e.app, &e.colaborador.1, &momento_de(miercoles, "00:00"), &momento_de(miercoles, "04:00")).await;
    assert_eq!((estado, codigo(&error)), (StatusCode::BAD_REQUEST, "horas_extra_dentro_del_horario"), "{error}");
}

#[sqlx::test]
async fn confirmar_revalida_que_siga_fuera_del_horario(pool: MySqlPool) {
    let e = escenario(&pool).await;
    let dia = ultimo_dia_laborable(&pool).await;
    sqlx::query("INSERT INTO feriados (fecha, nombre, activo, precargado, creado_en, actualizado_en) VALUES (?, 'Prueba', TRUE, FALSE, UTC_TIMESTAMP(3), UTC_TIMESTAMP(3))")
        .bind(dia)
        .execute(&pool)
        .await
        .expect("feriado de prueba");
    // En feriado se puede dentro del horario; si luego se desactiva el feriado, ese horario vuelve a ser laborable.
    let (estado, creada) = registrar_horas_extra_de_dia(&e.app, &e.supervisor.1, dia, "10:00", "12:00").await;
    assert_eq!(estado, StatusCode::CREATED, "{creada}");
    sqlx::query("UPDATE feriados SET activo = FALSE WHERE fecha = ?").bind(dia).execute(&pool).await.expect("desactivar");
    let id = id_de(&creada);
    let (estado, error) = accion_horas_extra(&e.app, &e.rrhh.1, id, "confirmar", None).await;
    assert_eq!((estado, codigo(&error)), (StatusCode::CONFLICT, "horas_extra_dentro_del_horario"), "{error}");
    assert!(error["mensaje"].as_str().unwrap_or("").contains("recha"), "sugiere rechazar: {error}");
    assert_eq!(estado_en_base(&pool, id).await, "pendiente_rrhh");
    assert_eq!(tramos_en_base(&pool, id).await, 0);
    // Rechazarlas sigue siendo posible.
    let (estado, _) = accion_horas_extra(&e.app, &e.rrhh.1, id, "rechazar", Some(json!({"motivo": "Ya no es feriado"}))).await;
    assert_eq!(estado, StatusCode::OK);
}

#[sqlx::test]
async fn fecha_anterior_al_primer_horario_usa_el_primero(pool: MySqlPool) {
    let e = escenario(&pool).await;
    // El departamento "se creó" hoy: su primer horario rige desde hoy y el registro es de días atrás.
    sqlx::query("UPDATE horarios_base SET vigente_desde = ? WHERE departamento_id = ?")
        .bind(hoy_en_panama())
        .bind(e.dep)
        .execute(&pool)
        .await
        .expect("mover el horario");
    let dia = ultimo_dia_laborable(&pool).await;
    let (estado, creada) = registrar_horas_extra_de_dia(&e.app, &e.colaborador.1, dia, "17:00", "18:00").await;
    assert_eq!(estado, StatusCode::CREATED, "{creada}");
    // Con ese mismo horario, dentro del turno sigue bloqueado.
    let (estado, error) = registrar_horas_extra_de_dia(&e.app, &e.colaborador.1, dia, "09:00", "10:00").await;
    assert_eq!((estado, codigo(&error)), (StatusCode::BAD_REQUEST, "horas_extra_dentro_del_horario"));
    // Y se calcula con ese primer horario: lo pendiente muestra monto.
    assert_eq!(creada["desglose"]["total_monto"], "6.25");
}

#[sqlx::test]
async fn tope_diario_con_decimales_pendiente_y_confirmada_dan_el_mismo_monto(pool: MySqlPool) {
    let e = escenario(&pool).await;
    // Tope diario de 2.34 h: la parte normal dura 140 minutos (2.3333... h), que no cabe en 2 decimales.
    let config = ConfiguracionRecargos { tope_diario_horas: "2.34".parse().unwrap(), ..Default::default() };
    guardar_recargos(&mut pool.acquire().await.expect("conexión"), &config).await.expect("guardar recargos");
    let dia = ultimo_dia_laborable(&pool).await;
    let pendiente = registrar_tres_horas(&e.app, &e.supervisor.1, dia).await;
    let (estado, confirmada) = accion_horas_extra(&e.app, &e.rrhh.1, id_de(&pendiente), "confirmar", None).await;
    assert_eq!(estado, StatusCode::OK, "{confirmada}");
    // 17:00-18:00 es un tramo; de 18:00 a 19:20 (80 minutos = 1.3333... h) llega el tope y el resto es el exceso.
    assert_eq!(tramos(&pendiente)[1]["horas"], "1.3333");
    assert_eq!(pendiente["desglose"]["total_monto"], confirmada["desglose"]["total_monto"]);
    assert_eq!(pendiente["desglose"]["tramos"], confirmada["desglose"]["tramos"]);
    let (_, mias) = listar_horas_extra(&e.app, &e.supervisor.1, "mias").await;
    assert_eq!(mias[0]["desglose"], confirmada["desglose"]);
}
