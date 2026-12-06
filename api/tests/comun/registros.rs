//! Patrón Fábrica de pruebas (registros): fechas relativas a hoy y llamadas a la API de incidencias, para que las
//! pruebas no dependan del día en que se corren. Los hechos se registran en el pasado.
#![allow(dead_code)] // cada archivo de pruebas usa solo algunos de estos ayudantes

use std::collections::HashSet;

use axum::http::StatusCode;
use chrono::{Datelike, NaiveDate, Weekday};
use gestio_api::fechas::hoy_en_panama;
use serde_json::{json, Value};
use sqlx::MySqlPool;

use super::pedir;

/// Si el día es de lunes a viernes.
pub fn es_entre_semana(dia: NaiveDate) -> bool {
    !matches!(dia.weekday(), Weekday::Sat | Weekday::Sun)
}

/// Fechas de los feriados activos (con las ocurrencias de los recurrentes) en los dos años anteriores a hoy.
pub async fn feriados(pool: &MySqlPool) -> HashSet<NaiveDate> {
    let hoy = hoy_en_panama();
    gestio_api::feriados::repo::feriados_activos_entre(pool, hoy - chrono::Duration::days(730), hoy)
        .await
        .expect("feriados")
}

/// Los `cantidad` días laborables (lunes a viernes, no feriados) más recientes anteriores a hoy, del más viejo al más nuevo.
pub async fn dias_laborables_anteriores(pool: &MySqlPool, cantidad: usize) -> Vec<NaiveDate> {
    let feriados = feriados(pool).await;
    let mut dias: Vec<NaiveDate> = hoy_en_panama()
        .pred_opt()
        .expect("día anterior")
        .iter_days()
        .rev()
        .filter(|dia| es_entre_semana(*dia) && !feriados.contains(dia))
        .take(cantidad)
        .collect();
    dias.reverse();
    dias
}

/// El día laborable más reciente anterior a hoy.
pub async fn ultimo_dia_laborable(pool: &MySqlPool) -> NaiveDate {
    dias_laborables_anteriores(pool, 1).await[0]
}

/// El último sábado anterior a hoy.
pub fn ultimo_sabado() -> NaiveDate {
    let mut dia = hoy_en_panama().pred_opt().expect("día anterior");
    while dia.weekday() != Weekday::Sat {
        dia = dia.pred_opt().expect("día anterior");
    }
    dia
}

/// Id de un motivo del catálogo precargado.
pub async fn motivo(pool: &MySqlPool, nombre: &str) -> u64 {
    let (id,): (u64,) = sqlx::query_as("SELECT id FROM motivos_incidencia WHERE nombre = ?")
        .bind(nombre)
        .fetch_one(pool)
        .await
        .expect("motivo de incidencia");
    id
}

/// Registra una ausencia por la API con un motivo del catálogo (a nombre propio).
pub async fn registrar_ausencia(
    app: &axum::Router,
    cookie: &str,
    inicio: NaiveDate,
    fin: NaiveDate,
    motivo_id: u64,
) -> (StatusCode, Value) {
    enviar(app, cookie, json!({"tipo": "ausencia", "fecha_inicio": inicio, "fecha_fin": fin, "motivo_id": motivo_id})).await
}

/// Registra una tardanza por la API con un motivo del catálogo (a nombre propio).
pub async fn registrar_tardanza(
    app: &axum::Router,
    cookie: &str,
    fecha: NaiveDate,
    llegada: &str,
    motivo_id: u64,
) -> (StatusCode, Value) {
    enviar(app, cookie, json!({"tipo": "tardanza", "fecha_inicio": fecha, "hora_llegada": llegada, "motivo_id": motivo_id}))
        .await
}

/// Envía un cuerpo cualquiera a `POST /api/incidencias`.
pub async fn enviar(app: &axum::Router, cookie: &str, cuerpo: Value) -> (StatusCode, Value) {
    let (estado, _, json) = pedir(app, "POST", "/api/incidencias", Some(cookie), Some(cuerpo)).await;
    (estado, json)
}

/// Decide una incidencia por la API.
pub async fn decidir(app: &axum::Router, cookie: &str, id: u64, decision: &str) -> (StatusCode, Value) {
    let ruta = format!("/api/incidencias/{id}/decidir");
    let (estado, _, json) = pedir(app, "POST", &ruta, Some(cookie), Some(json!({"decision": decision}))).await;
    (estado, json)
}

/// Lee una lista de la API de incidencias (`mias`, `departamento` o `pendientes`).
pub async fn listar(app: &axum::Router, cookie: &str, cual: &str) -> (StatusCode, Value) {
    let (estado, _, json) = pedir(app, "GET", &format!("/api/incidencias/{cual}"), Some(cookie), None).await;
    (estado, json)
}

/// Inserta por SQL una ausencia de un solo día (para lo que la API no deja crear) y devuelve su id.
pub async fn insertar_ausencia(pool: &MySqlPool, persona_id: u64, departamento_id: u64, dia: NaiveDate) -> u64 {
    let id = sqlx::query(
        "INSERT INTO incidencias (persona_id, departamento_id, tipo, fecha_inicio, fecha_fin, motivo_otro, estado, \
         registrada_por, creado_en, actualizado_en) \
         VALUES (?, ?, 'ausencia', ?, ?, 'Prueba', 'registrada', ?, UTC_TIMESTAMP(3), UTC_TIMESTAMP(3))",
    )
    .bind(persona_id)
    .bind(departamento_id)
    .bind(dia)
    .bind(dia)
    .bind(persona_id)
    .execute(pool)
    .await
    .expect("insertar ausencia")
    .last_insert_id();
    sqlx::query("INSERT INTO dias_incidencia (incidencia_id, persona_id, fecha) VALUES (?, ?, ?)")
        .bind(id)
        .bind(persona_id)
        .bind(dia)
        .execute(pool)
        .await
        .expect("insertar día de ausencia");
    id
}

/// Inserta por SQL una solicitud de días completos (vacaciones o permiso de día) con una unidad de cupo por día.
pub async fn insertar_solicitud_de_dias(
    pool: &MySqlPool,
    persona_id: u64,
    departamento_id: u64,
    tipo: &str,
    estado: &str,
    dias: &[NaiveDate],
) -> u64 {
    let inicio = *dias.iter().min().expect("al menos un día");
    let fin = *dias.iter().max().expect("al menos un día");
    let tipo_permiso: Option<u64> = if tipo == "permiso_dia" { Some(id_de_cita_medica(pool).await) } else { None };
    let id = sqlx::query(
        "INSERT INTO solicitudes (solicitante_id, departamento_id, tipo, tipo_permiso_id, fecha_inicio, fecha_fin, estado, \
         con_goce, enviada_en, creado_en, actualizado_en) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, UTC_TIMESTAMP(3), UTC_TIMESTAMP(3), UTC_TIMESTAMP(3))",
    )
    .bind(persona_id)
    .bind(departamento_id)
    .bind(tipo)
    .bind(tipo_permiso)
    .bind(inicio)
    .bind(fin)
    .bind(estado)
    .bind(tipo_permiso.map(|_| true))
    .execute(pool)
    .await
    .expect("insertar solicitud")
    .last_insert_id();
    for dia in dias {
        sqlx::query("INSERT INTO cupos_solicitud (solicitud_id, fecha, franja_inicio) VALUES (?, ?, NULL)")
            .bind(id)
            .bind(dia)
            .execute(pool)
            .await
            .expect("insertar cupo");
    }
    id
}

/// Id del tipo de permiso "Cita médica".
async fn id_de_cita_medica(pool: &MySqlPool) -> u64 {
    let (id,): (u64,) = sqlx::query_as("SELECT id FROM tipos_permiso WHERE nombre = 'Cita médica'")
        .fetch_one(pool)
        .await
        .expect("tipo de permiso");
    id
}

/// Inserta por SQL un permiso por horas aprobado de `desde` a `hasta` ("HH:MM") en ese día.
pub async fn insertar_permiso_por_horas_aprobado(
    pool: &MySqlPool,
    persona_id: u64,
    departamento_id: u64,
    dia: NaiveDate,
    desde: &str,
    hasta: &str,
) {
    insertar_permiso_por_horas(pool, persona_id, departamento_id, dia, desde, hasta, "aprobada").await;
}

/// Inserta por SQL un permiso por horas en el estado dado, de `desde` a `hasta` ("HH:MM") en ese día; devuelve su id.
pub async fn insertar_permiso_por_horas(
    pool: &MySqlPool,
    persona_id: u64,
    departamento_id: u64,
    dia: NaiveDate,
    desde: &str,
    hasta: &str,
    estado: &str,
) -> u64 {
    insertar_permiso_por_horas_de_varios_dias(pool, persona_id, departamento_id, (dia, dia), (desde, hasta), estado).await
}

/// Inserta por SQL un permiso por horas del `dias.0` al `dias.1` con las mismas horas `("HH:MM", "HH:MM")` cada día de
/// lunes a viernes, y sus cupos (una franja de 30 minutos por día); devuelve su id.
pub async fn insertar_permiso_por_horas_de_varios_dias(
    pool: &MySqlPool,
    persona_id: u64,
    departamento_id: u64,
    dias: (NaiveDate, NaiveDate),
    horas: (&str, &str),
    estado: &str,
) -> u64 {
    let tipo_permiso = id_de_cita_medica(pool).await;
    let id = sqlx::query(
        "INSERT INTO solicitudes (solicitante_id, departamento_id, tipo, tipo_permiso_id, fecha_inicio, fecha_fin,          hora_inicio, hora_fin, estado, con_goce, enviada_en, creado_en, actualizado_en)          VALUES (?, ?, 'permiso_horas', ?, ?, ?, ?, ?, ?, TRUE, UTC_TIMESTAMP(3), UTC_TIMESTAMP(3), UTC_TIMESTAMP(3))",
    )
    .bind(persona_id)
    .bind(departamento_id)
    .bind(tipo_permiso)
    .bind(dias.0)
    .bind(dias.1)
    .bind(horas.0)
    .bind(horas.1)
    .bind(estado)
    .execute(pool)
    .await
    .expect("insertar permiso por horas")
    .last_insert_id();
    let hora = |texto: &str| chrono::NaiveTime::parse_from_str(texto, "%H:%M").expect("hora");
    let cantidad = (hora(horas.1) - hora(horas.0)).num_minutes() / 30;
    for dia in dias.0.iter_days().take_while(|dia| *dia <= dias.1).filter(|dia| es_entre_semana(*dia)) {
        for i in 0..cantidad {
            let franja = hora(horas.0) + chrono::Duration::minutes(30 * i);
            sqlx::query("INSERT INTO cupos_solicitud (solicitud_id, fecha, franja_inicio) VALUES (?, ?, ?)")
                .bind(id)
                .bind(dia)
                .bind(franja)
                .execute(pool)
                .await
                .expect("insertar cupo del permiso");
        }
    }
    id
}

// ---------------------------------------------------------------------------
// Horas extra
// ---------------------------------------------------------------------------

/// Lunes de una semana completa ya pasada: `n = 1` es la semana anterior a la de hoy, `n = 2` la anterior a esa, etc.
/// Todos sus días (lunes a domingo) son anteriores a hoy y quedan dentro de los 60 días del plazo.
pub fn lunes_de_semana_pasada(n: i64) -> NaiveDate {
    gestio_api::horas_extra::lunes_de_la_semana(hoy_en_panama()) - chrono::Duration::days(7 * n)
}

/// Desactiva todos los feriados de la base, para probar semanas sin feriados precargados.
pub async fn desactivar_feriados(pool: &MySqlPool) {
    sqlx::query("UPDATE feriados SET activo = FALSE").execute(pool).await.expect("desactivar feriados");
}

/// Momento "AAAA-MM-DDTHH:MM" de un día a una hora ("HH:MM").
pub fn momento_de(dia: NaiveDate, hora: &str) -> String {
    format!("{dia}T{hora}")
}

/// Registra horas extra por la API (a nombre de quien tiene la cookie).
pub async fn registrar_horas_extra(app: &axum::Router, cookie: &str, inicio: &str, fin: &str) -> (StatusCode, Value) {
    let (estado, _, json) =
        pedir(app, "POST", "/api/horas-extra", Some(cookie), Some(json!({"inicio": inicio, "fin": fin}))).await;
    (estado, json)
}

/// Registra horas extra de `desde` a `hasta` ("HH:MM") en un mismo día.
pub async fn registrar_horas_extra_de_dia(
    app: &axum::Router,
    cookie: &str,
    dia: NaiveDate,
    desde: &str,
    hasta: &str,
) -> (StatusCode, Value) {
    registrar_horas_extra(app, cookie, &momento_de(dia, desde), &momento_de(dia, hasta)).await
}

/// Ejecuta una acción sobre un registro de horas extra: `aprobar-supervisor`, `confirmar` o `rechazar`.
pub async fn accion_horas_extra(
    app: &axum::Router,
    cookie: &str,
    id: u64,
    accion: &str,
    cuerpo: Option<Value>,
) -> (StatusCode, Value) {
    let (estado, _, json) =
        pedir(app, "POST", &format!("/api/horas-extra/{id}/{accion}"), Some(cookie), cuerpo.or(Some(json!({})))).await;
    (estado, json)
}

/// Lee una lista de la API de horas extra (`mias`, `bandeja-supervisor` o `bandeja-rrhh`).
pub async fn listar_horas_extra(app: &axum::Router, cookie: &str, cual: &str) -> (StatusCode, Value) {
    let (estado, _, json) = pedir(app, "GET", &format!("/api/horas-extra/{cual}"), Some(cookie), None).await;
    (estado, json)
}
