//! Patrón Fábrica de pruebas (solicitudes): personas con sesión, departamentos con horario y llamadas a la API
//! de solicitudes que comparten los archivos de pruebas de solicitudes y aprobaciones.
#![allow(dead_code)] // cada archivo de pruebas usa solo algunos de estos ayudantes

use axum::http::StatusCode;
use gestio_api::roles::Rol;
use serde_json::{json, Value};
use sqlx::MySqlPool;

use super::{crear_usuario, login, pedir};

pub const CONTRASENA: &str = "clave-segura-123";

/// Crea una persona con ese rol y departamento, inicia sesión y devuelve (id, cookie).
pub async fn persona_con_sesion(
    pool: &MySqlPool,
    app: &axum::Router,
    correo: &str,
    rol: Rol,
    departamento_id: Option<u64>,
) -> (u64, String) {
    let id = crear_usuario(pool, correo, CONTRASENA, rol, false).await;
    sqlx::query("UPDATE usuarios SET departamento_id = ? WHERE id = ?")
        .bind(departamento_id)
        .bind(id)
        .execute(pool)
        .await
        .expect("ubicar persona");
    let (estado, cookie) = login(app, correo, CONTRASENA).await;
    assert_eq!(estado, StatusCode::OK);
    (id, cookie.expect("cookie de la persona"))
}

/// Crea un departamento con horario lunes a viernes 08:00 a 17:00 vigente desde 2026-01-01.
pub async fn departamento(
    pool: &MySqlPool,
    nombre: &str,
    supervisor_id: Option<u64>,
    limite_por_dia: u32,
    limite_por_hora: u32,
) -> u64 {
    let id = sqlx::query(
        "INSERT INTO departamentos (nombre, supervisor_id, limite_por_dia, limite_por_hora, creado_en, actualizado_en) \
         VALUES (?, ?, ?, ?, UTC_TIMESTAMP(3), UTC_TIMESTAMP(3))",
    )
    .bind(nombre)
    .bind(supervisor_id)
    .bind(limite_por_dia)
    .bind(limite_por_hora)
    .execute(pool)
    .await
    .expect("insertar departamento")
    .last_insert_id();
    sqlx::query(
        "INSERT INTO horarios_base (departamento_id, vigente_desde, dias_laborables, hora_entrada, hora_salida, \
         almuerzo_minutos, creado_en) VALUES (?, '2026-01-01', 'lun,mar,mie,jue,vie', '08:00', '17:00', 60, UTC_TIMESTAMP(3))",
    )
    .bind(id)
    .execute(pool)
    .await
    .expect("insertar horario");
    id
}

/// Id de un tipo de permiso del catálogo precargado.
pub async fn tipo_permiso(pool: &MySqlPool, nombre: &str) -> u64 {
    let (id,): (u64,) = sqlx::query_as("SELECT id FROM tipos_permiso WHERE nombre = ?")
        .bind(nombre)
        .fetch_one(pool)
        .await
        .expect("tipo de permiso");
    id
}

/// Pide unas vacaciones por la API.
pub async fn pedir_vacaciones(app: &axum::Router, cookie: &str, inicio: &str, fin: &str) -> (StatusCode, Value) {
    let cuerpo = json!({"tipo": "vacaciones", "fecha_inicio": inicio, "fecha_fin": fin});
    let (estado, _, json) = pedir(app, "POST", "/api/solicitudes", Some(cookie), Some(cuerpo)).await;
    (estado, json)
}

/// Pide un permiso de día (un solo día) por la API.
pub async fn pedir_permiso_de_dia(app: &axum::Router, cookie: &str, tipo_permiso_id: u64, dia: &str) -> (StatusCode, Value) {
    let cuerpo = json!({"tipo": "permiso_dia", "tipo_permiso_id": tipo_permiso_id, "fecha_inicio": dia});
    let (estado, _, json) = pedir(app, "POST", "/api/solicitudes", Some(cookie), Some(cuerpo)).await;
    (estado, json)
}

/// Pide un permiso por horas por la API.
pub async fn pedir_permiso_por_horas(
    app: &axum::Router,
    cookie: &str,
    tipo_permiso_id: u64,
    dia: &str,
    desde: &str,
    hasta: &str,
) -> (StatusCode, Value) {
    let cuerpo = json!({
        "tipo": "permiso_horas", "tipo_permiso_id": tipo_permiso_id,
        "fecha_inicio": dia, "hora_inicio": desde, "hora_fin": hasta
    });
    let (estado, _, json) = pedir(app, "POST", "/api/solicitudes", Some(cookie), Some(cuerpo)).await;
    (estado, json)
}

/// Pide un permiso por horas de varios días (las mismas horas cada día laborable del rango) por la API.
pub async fn pedir_permiso_por_horas_entre(
    app: &axum::Router,
    cookie: &str,
    tipo_permiso_id: u64,
    dias: (&str, &str),
    horas: (&str, &str),
) -> (StatusCode, Value) {
    let cuerpo = json!({
        "tipo": "permiso_horas", "tipo_permiso_id": tipo_permiso_id,
        "fecha_inicio": dias.0, "fecha_fin": dias.1, "hora_inicio": horas.0, "hora_fin": horas.1
    });
    let (estado, _, json) = pedir(app, "POST", "/api/solicitudes", Some(cookie), Some(cuerpo)).await;
    (estado, json)
}

/// Lee de la auditoría el último evento de esa acción: (valor_nuevo, usuario_id).
pub async fn ultimo_evento(pool: &MySqlPool, accion: &str) -> (Option<Value>, Option<u64>) {
    let (nuevo, actor): (Option<String>, Option<u64>) = sqlx::query_as(
        "SELECT CAST(valor_nuevo AS CHAR), usuario_id FROM auditoria WHERE accion = ? ORDER BY id DESC LIMIT 1",
    )
    .bind(accion)
    .fetch_one(pool)
    .await
    .expect("evento de auditoría");
    (nuevo.map(|texto| serde_json::from_str(&texto).unwrap()), actor)
}

/// Estado guardado en la base de una solicitud.
pub async fn estado_guardado(pool: &MySqlPool, id: u64) -> String {
    let (estado,): (String,) = sqlx::query_as("SELECT estado FROM solicitudes WHERE id = ?")
        .bind(id)
        .fetch_one(pool)
        .await
        .expect("estado de la solicitud");
    estado
}

/// Lleva una solicitud hasta `aprobada` por los endpoints reales: supervisor primero (si le toca) y luego RRHH.
pub async fn aprobar_por_api(pool: &MySqlPool, app: &axum::Router, id: u64, cookie_supervisor: &str, cookie_rrhh: &str) {
    if estado_guardado(pool, id).await == "pendiente_supervisor" {
        let ruta = format!("/api/solicitudes/{id}/aprobar-supervisor");
        let (estado, _, _) = pedir(app, "POST", &ruta, Some(cookie_supervisor), Some(json!({}))).await;
        assert_eq!(estado, StatusCode::OK, "aprobación del supervisor");
    }
    if estado_guardado(pool, id).await == "pendiente_rrhh" {
        let ruta = format!("/api/solicitudes/{id}/aprobar-rrhh");
        let (estado, _, _) = pedir(app, "POST", &ruta, Some(cookie_rrhh), Some(json!({}))).await;
        assert_eq!(estado, StatusCode::OK, "aprobación de RRHH");
    }
    assert_eq!(estado_guardado(pool, id).await, "aprobada");
}
