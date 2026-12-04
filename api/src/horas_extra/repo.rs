//! Patrón Repositorio: único lugar con el SQL de `horas_extra` y `tramos_horas_extra`.

use std::collections::HashMap;

use chrono::{NaiveDate, NaiveDateTime};
use rust_decimal::Decimal;
use sqlx::QueryBuilder;

use super::calculo::Tramo;
use super::modelo::{DatosHorasExtra, HorasExtraBloqueada, HorasExtraFila, TramoFila};
use super::reglas::{codigo_de_periodo, codigo_de_tipo_dia, EstadoHorasExtra};
use crate::departamentos::modelo::Departamento;
use crate::error::ErrorApi;

/// Máximo de registros en la lista de la persona.
pub const MAXIMO_EN_LISTA: i64 = 200;

/// Consulta base: el registro con los nombres de la persona y del departamento y el salario actual de la persona.
const SELECCION: &str = "SELECT h.id, h.persona_id, CONCAT(p.nombre, ' ', p.apellido) AS persona_nombre, \
    p.salario_mensual, h.departamento_id, d.nombre AS departamento_nombre, h.inicio, h.fin, h.comentario, h.estado, \
    h.motivo_rechazo, h.creado_en \
    FROM horas_extra h \
    JOIN usuarios p ON p.id = h.persona_id \
    JOIN departamentos d ON d.id = h.departamento_id";

/// Inserta el registro con su estado y devuelve su id.
pub async fn insertar(conexion: &mut sqlx::MySqlConnection, datos: &DatosHorasExtra) -> Result<u64, ErrorApi> {
    let resultado = sqlx::query(
        "INSERT INTO horas_extra (persona_id, departamento_id, inicio, fin, comentario, estado, creado_en, actualizado_en) \
         VALUES (?, ?, ?, ?, ?, ?, UTC_TIMESTAMP(3), UTC_TIMESTAMP(3))",
    )
    .bind(datos.persona_id)
    .bind(datos.departamento_id)
    .bind(datos.inicio)
    .bind(datos.fin)
    .bind(&datos.comentario)
    .bind(datos.estado.codigo())
    .execute(conexion)
    .await?;
    Ok(resultado.last_insert_id())
}

/// Guarda cada tramo del desglose al confirmar.
pub async fn insertar_tramos(
    conexion: &mut sqlx::MySqlConnection,
    horas_extra_id: u64,
    tramos: &[Tramo],
) -> Result<(), ErrorApi> {
    if tramos.is_empty() {
        return Ok(());
    }
    // Solo se arma la lista de marcadores `(?, ?, ...)`; los valores siempre van con `.bind()`.
    let mut consulta = QueryBuilder::new(
        "INSERT INTO tramos_horas_extra (horas_extra_id, fecha, inicio, fin, horas, periodo, tipo_dia, factor_art33, \
         recargo_dia, excede_tope, factor_total) ",
    );
    consulta.push_values(tramos, |mut fila, tramo| {
        fila.push_bind(horas_extra_id)
            .push_bind(tramo.fecha)
            .push_bind(tramo.inicio)
            .push_bind(tramo.fin)
            .push_bind(tramo.horas)
            .push_bind(codigo_de_periodo(tramo.periodo))
            .push_bind(codigo_de_tipo_dia(tramo.tipo_dia))
            .push_bind(tramo.factor_art33)
            .push_bind(tramo.recargo_dia)
            .push_bind(tramo.excede_tope)
            .push_bind(tramo.factor_total);
    });
    consulta.build().execute(conexion).await?;
    Ok(())
}

/// Pasa el registro al estado dado y guarda quién decidió en cada nivel y el motivo del rechazo.
pub async fn guardar_decision(
    conexion: &mut sqlx::MySqlConnection,
    id: u64,
    estado: EstadoHorasExtra,
    decidida_supervisor_por: Option<u64>,
    decidida_rrhh_por: Option<u64>,
    motivo_rechazo: Option<&str>,
) -> Result<(), ErrorApi> {
    sqlx::query(
        "UPDATE horas_extra SET estado = ?, \
         decidida_supervisor_por = COALESCE(?, decidida_supervisor_por), \
         decidida_rrhh_por = COALESCE(?, decidida_rrhh_por), \
         motivo_rechazo = COALESCE(?, motivo_rechazo), actualizado_en = UTC_TIMESTAMP(3) WHERE id = ?",
    )
    .bind(estado.codigo())
    .bind(decidida_supervisor_por)
    .bind(decidida_rrhh_por)
    .bind(motivo_rechazo)
    .bind(id)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Busca el registro (con los nombres unidos) por id.
pub async fn buscar_por_id(conexion: &mut sqlx::MySqlConnection, id: u64) -> Result<Option<HorasExtraFila>, ErrorApi> {
    let fila = sqlx::query_as::<_, HorasExtraFila>(&format!("{SELECCION} WHERE h.id = ?"))
        .bind(id)
        .fetch_optional(conexion)
        .await?;
    Ok(fila)
}

/// Persona y departamento del registro, sin bloquear nada: dicen qué bloquear antes de abrir la transacción.
pub async fn persona_y_departamento_de<'e, E: sqlx::MySqlExecutor<'e>>(
    ejecutor: E,
    id: u64,
) -> Result<Option<(u64, u64)>, ErrorApi> {
    let fila = sqlx::query_as("SELECT persona_id, departamento_id FROM horas_extra WHERE id = ?")
        .bind(id)
        .fetch_optional(ejecutor)
        .await?;
    Ok(fila)
}

/// Bloquea solo la fila de `horas_extra` (sin unir otras tablas, para no bloquear usuarios) y la lee de nuevo.
pub async fn bloquear_para_decidir(
    conexion: &mut sqlx::MySqlConnection,
    id: u64,
) -> Result<Option<HorasExtraBloqueada>, ErrorApi> {
    let fila = sqlx::query_as::<_, HorasExtraBloqueada>(
        "SELECT persona_id, departamento_id, inicio, fin, estado FROM horas_extra WHERE id = ? FOR UPDATE",
    )
    .bind(id)
    .fetch_optional(conexion)
    .await?;
    Ok(fila)
}

/// Lee el departamento con bloqueo compartido: nadie le cambia el supervisor mientras dura la transacción.
pub async fn bloquear_departamento_para_lectura(
    conexion: &mut sqlx::MySqlConnection,
    id: u64,
) -> Result<Option<Departamento>, ErrorApi> {
    let departamento = sqlx::query_as::<_, Departamento>("SELECT * FROM departamentos WHERE id = ? LOCK IN SHARE MODE")
        .bind(id)
        .fetch_optional(conexion)
        .await?;
    Ok(departamento)
}

/// Intervalos `(inicio, fin)` de los registros no rechazados de la persona que tocan la ventana `desde`..`hasta`.
pub async fn intervalos_activos_entre(
    conexion: &mut sqlx::MySqlConnection,
    persona_id: u64,
    desde: NaiveDateTime,
    hasta: NaiveDateTime,
) -> Result<Vec<(NaiveDateTime, NaiveDateTime)>, ErrorApi> {
    let filas = sqlx::query_as(
        "SELECT inicio, fin FROM horas_extra WHERE persona_id = ? AND estado <> 'rechazada' AND inicio < ? AND fin > ?",
    )
    .bind(persona_id)
    .bind(hasta)
    .bind(desde)
    .fetch_all(conexion)
    .await?;
    Ok(filas)
}

/// Horas ya confirmadas de la persona por fecha, de `desde` a `hasta` (lo que cuenta para los topes del art. 36).
pub async fn horas_confirmadas_por_fecha(
    conexion: &mut sqlx::MySqlConnection,
    persona_id: u64,
    desde: NaiveDate,
    hasta: NaiveDate,
) -> Result<HashMap<NaiveDate, Decimal>, ErrorApi> {
    let filas: Vec<(NaiveDate, Decimal)> = sqlx::query_as(
        "SELECT t.fecha, SUM(t.horas) FROM tramos_horas_extra t JOIN horas_extra h ON h.id = t.horas_extra_id \
         WHERE h.persona_id = ? AND h.estado = 'confirmada' AND t.fecha BETWEEN ? AND ? GROUP BY t.fecha",
    )
    .bind(persona_id)
    .bind(desde)
    .bind(hasta)
    .fetch_all(conexion)
    .await?;
    Ok(filas.into_iter().collect())
}

/// Tramos congelados de cada registro confirmado, por orden de inicio (una sola consulta para todos).
pub async fn tramos_de(
    conexion: &mut sqlx::MySqlConnection,
    registros: &[u64],
) -> Result<HashMap<u64, Vec<TramoFila>>, ErrorApi> {
    let mut por_registro: HashMap<u64, Vec<TramoFila>> = HashMap::new();
    if registros.is_empty() {
        return Ok(por_registro);
    }
    // Solo se arma la lista de marcadores `(?, ?, ...)`; los valores siempre van con `.bind()`.
    let mut consulta = QueryBuilder::new(
        "SELECT horas_extra_id, fecha, inicio, fin, horas, periodo, tipo_dia, factor_art33, recargo_dia, excede_tope, \
         factor_total FROM tramos_horas_extra WHERE horas_extra_id IN (",
    );
    let mut separados = consulta.separated(", ");
    for id in registros {
        separados.push_bind(*id);
    }
    consulta.push(") ORDER BY inicio, id");
    let filas: Vec<TramoFila> = consulta.build_query_as().fetch_all(conexion).await?;
    for fila in filas {
        por_registro.entry(fila.horas_extra_id).or_default().push(fila);
    }
    Ok(por_registro)
}

/// Registros de una persona, el más reciente primero (máximo 200).
pub async fn listar_de_persona(
    conexion: &mut sqlx::MySqlConnection,
    persona_id: u64,
) -> Result<Vec<HorasExtraFila>, ErrorApi> {
    let filas = sqlx::query_as::<_, HorasExtraFila>(&format!(
        "{SELECCION} WHERE h.persona_id = ? ORDER BY h.inicio DESC, h.id DESC LIMIT ?"
    ))
    .bind(persona_id)
    .bind(MAXIMO_EN_LISTA)
    .fetch_all(conexion)
    .await?;
    Ok(filas)
}

/// `pendiente_supervisor` de los departamentos que lidera esa persona (sin los suyos), por orden de registro.
pub async fn pendientes_del_supervisor(
    conexion: &mut sqlx::MySqlConnection,
    supervisor_id: u64,
) -> Result<Vec<HorasExtraFila>, ErrorApi> {
    let filas = sqlx::query_as::<_, HorasExtraFila>(&format!(
        "{SELECCION} WHERE d.supervisor_id = ? AND h.estado = 'pendiente_supervisor' AND h.persona_id <> ? ORDER BY h.id"
    ))
    .bind(supervisor_id)
    .bind(supervisor_id)
    .fetch_all(conexion)
    .await?;
    Ok(filas)
}

/// Registros que decide RRHH: `pendiente_rrhh` y los `pendiente_supervisor` de departamentos sin supervisor o cuyo
/// supervisor es la propia persona (no puede decidir sobre lo suyo), por orden de registro.
pub async fn pendientes_de_rrhh(conexion: &mut sqlx::MySqlConnection) -> Result<Vec<HorasExtraFila>, ErrorApi> {
    let filas = sqlx::query_as::<_, HorasExtraFila>(&format!(
        "{SELECCION} WHERE h.estado = 'pendiente_rrhh' OR (h.estado = 'pendiente_supervisor' \
         AND (d.supervisor_id IS NULL OR d.supervisor_id = h.persona_id)) ORDER BY h.id"
    ))
    .fetch_all(conexion)
    .await?;
    Ok(filas)
}
