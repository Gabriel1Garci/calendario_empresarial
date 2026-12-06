//! Patrón Fábrica de pruebas (planilla): inserta directo en las tablas registros ya decididos con fechas pasadas fijas
//! (octubre de 2026) para que las pruebas no dependan del día en que se corren ni del plazo de 60 días de la API.
#![allow(dead_code)] // cada archivo de pruebas usa solo algunos de estos ayudantes

use std::str::FromStr;

use axum::http::StatusCode;
use chrono::NaiveDate;
use gestio_api::roles::Rol;
use rust_decimal::Decimal;
use serde_json::{json, Value};
use sqlx::MySqlPool;

use super::registros::insertar_ausencia;
use super::solicitudes::{departamento, persona_con_sesion};
use super::{app_de_prueba, pedir};

/// Fecha de octubre de 2026 (las quincenas de prueba: lunes a viernes, sin feriados, 11 días laborables cada una).
pub fn octubre(dia: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 10, dia).expect("día de octubre")
}

/// Genera la quincena por la API.
pub async fn generar_quincena(app: &axum::Router, rrhh: &str, anio: i32, mes: u32, mitad: &str) -> (StatusCode, Value) {
    let cuerpo = json!({"anio": anio, "mes": mes, "mitad": mitad});
    let (estado, _, json) = pedir(app, "POST", "/api/planillas/quincenas", Some(rrhh), Some(cuerpo)).await;
    (estado, json)
}

/// Recalcula el borrador por la API.
pub async fn recalcular(app: &axum::Router, rrhh: &str, id: u64) -> (StatusCode, Value) {
    let (estado, _, json) = pedir(app, "POST", &format!("/api/planillas/{id}/recalcular"), Some(rrhh), None).await;
    (estado, json)
}

/// Lee una ruta GET y devuelve estado y cuerpo.
pub async fn leer(app: &axum::Router, cookie: &str, ruta: &str) -> (StatusCode, Value) {
    let (estado, _, json) = pedir(app, "GET", ruta, Some(cookie), None).await;
    (estado, json)
}

/// Pone salario y fecha de ingreso a una persona (el ingreso `None` lo deja sin fecha).
pub async fn pagar(pool: &MySqlPool, persona_id: u64, salario: Option<&str>, ingreso: Option<&str>) {
    sqlx::query("UPDATE usuarios SET salario_mensual = ?, fecha_ingreso = ? WHERE id = ?")
        .bind(salario)
        .bind(ingreso)
        .bind(persona_id)
        .execute(pool)
        .await
        .expect("pagar persona");
}

/// Marca como cerrada una planilla (para probar el orden de las quincenas sin esperar al cierre de la tarea 3).
pub async fn cerrar_directo(pool: &MySqlPool, planilla_id: u64, rrhh_id: u64) {
    sqlx::query("UPDATE planillas SET estado = 'cerrada', cerrada_por = ?, cerrada_en = UTC_TIMESTAMP(3) WHERE id = ?")
        .bind(rrhh_id)
        .bind(planilla_id)
        .execute(pool)
        .await
        .expect("cerrar planilla");
}

/// Solicitud de días completos con el estado y la goce dados (`con_goce` solo aplica al permiso de día).
async fn insertar_solicitud(
    pool: &MySqlPool,
    persona_id: u64,
    departamento_id: u64,
    tipo: &str,
    estado: &str,
    con_goce: Option<bool>,
    (inicio, fin): (NaiveDate, NaiveDate),
) -> u64 {
    let (tipo_permiso,): (u64,) = sqlx::query_as("SELECT id FROM tipos_permiso WHERE nombre = 'Cita médica'")
        .fetch_one(pool)
        .await
        .expect("tipo de permiso");
    let tipo_permiso = (tipo != "vacaciones").then_some(tipo_permiso);
    sqlx::query(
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
    .bind(con_goce)
    .execute(pool)
    .await
    .expect("insertar solicitud")
    .last_insert_id()
}

/// Vacaciones del estado dado de `inicio` a `fin`; devuelve su id.
pub async fn insertar_vacaciones(
    pool: &MySqlPool,
    persona_id: u64,
    departamento_id: u64,
    estado: &str,
    inicio: NaiveDate,
    fin: NaiveDate,
) -> u64 {
    insertar_solicitud(pool, persona_id, departamento_id, "vacaciones", estado, None, (inicio, fin)).await
}

/// Permiso de día (con o sin goce) del estado dado; devuelve su id.
pub async fn insertar_permiso_de_dia(
    pool: &MySqlPool,
    persona_id: u64,
    departamento_id: u64,
    estado: &str,
    con_goce: bool,
    inicio: NaiveDate,
    fin: NaiveDate,
) -> u64 {
    insertar_solicitud(pool, persona_id, departamento_id, "permiso_dia", estado, Some(con_goce), (inicio, fin)).await
}

/// Permiso por horas sin goce aprobado de `desde` a `hasta` ("HH:MM") en un día; devuelve su id.
pub async fn insertar_permiso_horas_sin_goce(
    pool: &MySqlPool,
    persona_id: u64,
    departamento_id: u64,
    dia: NaiveDate,
    desde: &str,
    hasta: &str,
) -> u64 {
    insertar_permiso_horas_sin_goce_entre(pool, persona_id, departamento_id, (dia, dia), desde, hasta).await
}

/// Permiso por horas aprobado sin goce del `dias.0` al `dias.1`, con las mismas horas cada día laborable; devuelve su id.
pub async fn insertar_permiso_horas_sin_goce_entre(
    pool: &MySqlPool,
    persona_id: u64,
    departamento_id: u64,
    dias: (NaiveDate, NaiveDate),
    desde: &str,
    hasta: &str,
) -> u64 {
    let (tipo_permiso,): (u64,) = sqlx::query_as("SELECT id FROM tipos_permiso WHERE nombre = 'Trámite personal'")
        .fetch_one(pool)
        .await
        .expect("tipo de permiso");
    sqlx::query(
        "INSERT INTO solicitudes (solicitante_id, departamento_id, tipo, tipo_permiso_id, fecha_inicio, fecha_fin, \
         hora_inicio, hora_fin, estado, con_goce, enviada_en, creado_en, actualizado_en) \
         VALUES (?, ?, 'permiso_horas', ?, ?, ?, ?, ?, 'aprobada', FALSE, UTC_TIMESTAMP(3), UTC_TIMESTAMP(3), UTC_TIMESTAMP(3))",
    )
    .bind(persona_id)
    .bind(departamento_id)
    .bind(tipo_permiso)
    .bind(dias.0)
    .bind(dias.1)
    .bind(desde)
    .bind(hasta)
    .execute(pool)
    .await
    .expect("insertar permiso por horas")
    .last_insert_id()
}

/// Ausencia de un día en el estado dado (`registrada`, `justificada` o `injustificada`); devuelve su id.
pub async fn insertar_ausencia_con_estado(
    pool: &MySqlPool,
    persona_id: u64,
    departamento_id: u64,
    dia: NaiveDate,
    estado: &str,
) -> u64 {
    let id = insertar_ausencia(pool, persona_id, departamento_id, dia).await;
    sqlx::query("UPDATE incidencias SET estado = ? WHERE id = ?")
        .bind(estado)
        .bind(id)
        .execute(pool)
        .await
        .expect("estado de la ausencia");
    id
}

/// Tardanza de `minutos` en el estado dado; devuelve su id.
pub async fn insertar_tardanza(
    pool: &MySqlPool,
    persona_id: u64,
    departamento_id: u64,
    dia: NaiveDate,
    minutos: u32,
    estado: &str,
) -> u64 {
    let id = sqlx::query(
        "INSERT INTO incidencias (persona_id, departamento_id, tipo, fecha_inicio, fecha_fin, hora_inicio, hora_llegada, \
         minutos, motivo_otro, estado, registrada_por, creado_en, actualizado_en) \
         VALUES (?, ?, 'tardanza', ?, ?, '08:00', '08:30', ?, 'Prueba', ?, ?, UTC_TIMESTAMP(3), UTC_TIMESTAMP(3))",
    )
    .bind(persona_id)
    .bind(departamento_id)
    .bind(dia)
    .bind(dia)
    .bind(minutos)
    .bind(estado)
    .bind(persona_id)
    .execute(pool)
    .await
    .expect("insertar tardanza")
    .last_insert_id();
    sqlx::query("INSERT INTO dias_incidencia (incidencia_id, persona_id, fecha) VALUES (?, ?, ?)")
        .bind(id)
        .bind(persona_id)
        .bind(dia)
        .execute(pool)
        .await
        .expect("día de la tardanza");
    id
}

/// Registro de horas extra del estado dado con tramos `(fecha, horas, factor_total)` ya congelados; devuelve su id.
/// Los tramos solo se guardan si el registro está `confirmada`.
pub async fn insertar_horas_extra(
    pool: &MySqlPool,
    persona_id: u64,
    departamento_id: u64,
    estado: &str,
    tramos: &[(NaiveDate, &str, &str)],
) -> u64 {
    let primera = tramos.first().map_or(octubre(1), |tramo| tramo.0);
    let inicio = primera.and_hms_opt(18, 0, 0).expect("hora");
    let fin = primera.and_hms_opt(20, 0, 0).expect("hora");
    let id = sqlx::query(
        "INSERT INTO horas_extra (persona_id, departamento_id, inicio, fin, estado, creado_en, actualizado_en) \
         VALUES (?, ?, ?, ?, ?, UTC_TIMESTAMP(3), UTC_TIMESTAMP(3))",
    )
    .bind(persona_id)
    .bind(departamento_id)
    .bind(inicio)
    .bind(fin)
    .bind(estado)
    .execute(pool)
    .await
    .expect("insertar horas extra")
    .last_insert_id();
    if estado == "confirmada" {
        for (fecha, horas, factor) in tramos {
            sqlx::query(
                "INSERT INTO tramos_horas_extra (horas_extra_id, fecha, inicio, fin, horas, periodo, tipo_dia, factor_art33, \
                 recargo_dia, excede_tope, factor_total) VALUES (?, ?, ?, ?, ?, 'nocturno', 'laborable', 1.5, 0, FALSE, ?)",
            )
            .bind(id)
            .bind(fecha)
            .bind(fecha.and_hms_opt(18, 0, 0).expect("hora"))
            .bind(fecha.and_hms_opt(20, 0, 0).expect("hora"))
            .bind(horas)
            .bind(factor)
            .execute(pool)
            .await
            .expect("insertar tramo");
        }
    }
    id
}

/// Personas de las pruebas: un colaborador y un supervisor en Ventas y RRHH en otro departamento, todos con
/// salario 880 e ingreso en 2020.
pub struct Escenario {
    pub app: axum::Router,
    pub dep: u64,
    pub supervisor: (u64, String),
    pub rrhh: (u64, String),
    pub colaborador: (u64, String),
}

/// Arma el escenario base.
pub async fn escenario(pool: &MySqlPool) -> Escenario {
    let app = app_de_prueba(pool.clone()).await;
    let supervisor = persona_con_sesion(pool, &app, "sup@empresa.com", Rol::Supervisor, None).await;
    let dep = departamento(pool, "Ventas", Some(supervisor.0), 5, 5).await;
    let dep_rrhh = departamento(pool, "Gestion Humana", None, 5, 5).await;
    let rrhh = persona_con_sesion(pool, &app, "rrhh@empresa.com", Rol::Rrhh, Some(dep_rrhh)).await;
    let colaborador = persona_con_sesion(pool, &app, "col@empresa.com", Rol::Colaborador, Some(dep)).await;
    sqlx::query("UPDATE usuarios SET departamento_id = ? WHERE id = ?")
        .bind(dep)
        .bind(supervisor.0)
        .execute(pool)
        .await
        .expect("ubicar supervisor");
    for id in [supervisor.0, colaborador.0, rrhh.0] {
        pagar(pool, id, Some("880"), Some("2020-01-01")).await;
    }
    Escenario { app, dep, supervisor, rrhh, colaborador }
}

/// Número decimal de un campo de texto del JSON.
pub fn decimal(valor: &Value) -> Decimal {
    Decimal::from_str(valor.as_str().unwrap_or_else(|| panic!("se esperaba texto decimal, llegó {valor}"))).expect("decimal")
}

/// Decimal de un número escrito en el test.
pub fn d(texto: &str) -> Decimal {
    Decimal::from_str(texto).expect("decimal")
}

/// Recibo (resumen) de una persona dentro del detalle de la planilla.
pub fn recibo_de(detalle: &Value, persona_id: u64) -> &Value {
    detalle["recibos"]
        .as_array()
        .expect("recibos")
        .iter()
        .find(|recibo| recibo["persona"]["id"] == persona_id)
        .unwrap_or_else(|| panic!("no hay recibo de la persona {persona_id}"))
}

/// Monto del concepto (clase) de un recibo, o `None` si no hay línea de esa clase.
pub fn concepto(recibo: &Value, clase: &str) -> Option<Decimal> {
    recibo["conceptos"].get(clase).map(decimal)
}
