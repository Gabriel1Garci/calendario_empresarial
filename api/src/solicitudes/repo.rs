//! Patrón Repositorio: único lugar con el SQL de `solicitudes` y `cupos_solicitud`; el resto del código
//! pide datos por función.

use std::collections::HashMap;

use chrono::{NaiveDate, NaiveTime};
use sqlx::QueryBuilder;

use crate::error::ErrorApi;
use crate::solicitudes::modelo::{CambioDeEstado, DatosSolicitud, PersonaResumen, SolicitudFila};
use crate::solicitudes::reglas::{EstadoSolicitud, SolicitudActiva, TipoSolicitud, UnidadCupo};

/// Inserta una solicitud con el estado dado y devuelve su id.
pub async fn insertar<'e, E: sqlx::MySqlExecutor<'e>>(
    ejecutor: E,
    solicitante_id: u64,
    departamento_id: u64,
    datos: &DatosSolicitud,
    estado: EstadoSolicitud,
) -> Result<u64, ErrorApi> {
    let resultado = sqlx::query(
        "INSERT INTO solicitudes (solicitante_id, departamento_id, tipo, tipo_permiso_id, fecha_inicio, fecha_fin, \
         hora_inicio, hora_fin, comentario, estado, con_goce, enviada_en, creado_en, actualizado_en) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, UTC_TIMESTAMP(3), UTC_TIMESTAMP(3), UTC_TIMESTAMP(3))",
    )
    .bind(solicitante_id)
    .bind(departamento_id)
    .bind(datos.tipo.codigo())
    .bind(datos.tipo_permiso_id)
    .bind(datos.fecha_inicio)
    .bind(datos.fecha_fin)
    .bind(datos.hora_inicio)
    .bind(datos.hora_fin)
    .bind(&datos.comentario)
    .bind(estado.codigo())
    .bind(datos.con_goce)
    .execute(ejecutor)
    .await?;
    Ok(resultado.last_insert_id())
}

/// Reemplaza los datos de una solicitud devuelta por los del reenvío y la deja en `estado` como envío nuevo.
pub async fn reemplazar_para_reenvio<'e, E: sqlx::MySqlExecutor<'e>>(
    ejecutor: E,
    id: u64,
    departamento_id: u64,
    datos: &DatosSolicitud,
    estado: EstadoSolicitud,
) -> Result<(), ErrorApi> {
    sqlx::query(
        "UPDATE solicitudes SET departamento_id = ?, tipo = ?, tipo_permiso_id = ?, fecha_inicio = ?, fecha_fin = ?, \
         hora_inicio = ?, hora_fin = ?, comentario = ?, estado = ?, con_goce = ?, motivo_rechazo = NULL, \
         mensaje_devolucion = NULL, decidida_supervisor_por = NULL, decidida_rrhh_por = NULL, \
         enviada_en = UTC_TIMESTAMP(3), actualizado_en = UTC_TIMESTAMP(3) WHERE id = ?",
    )
    .bind(departamento_id)
    .bind(datos.tipo.codigo())
    .bind(datos.tipo_permiso_id)
    .bind(datos.fecha_inicio)
    .bind(datos.fecha_fin)
    .bind(datos.hora_inicio)
    .bind(datos.hora_fin)
    .bind(&datos.comentario)
    .bind(estado.codigo())
    .bind(datos.con_goce)
    .bind(id)
    .execute(ejecutor)
    .await?;
    Ok(())
}

/// Inserta las unidades de cupo de una solicitud recién creada. A propósito NO hace ningún `DELETE` previo: en una
/// solicitud nueva no hay nada que borrar, y un `DELETE ... WHERE solicitud_id = ?` que no encuentra filas toma, bajo
/// REPEATABLE READ, un bloqueo de hueco al final de `idx_cupos_solicitud`. Dos pedidos simultáneos de departamentos
/// distintos (que no se serializan por el bloqueo del departamento) se bloquearían entre sí al insertar: deadlock.
pub async fn insertar_unidades(
    conexion: &mut sqlx::MySqlConnection,
    solicitud_id: u64,
    unidades: &[UnidadCupo],
) -> Result<(), ErrorApi> {
    if unidades.is_empty() {
        return Ok(());
    }
    // Solo se arma la lista de marcadores `(?, ?, ?)`; los valores siempre van con `.bind()`.
    let mut consulta = QueryBuilder::new("INSERT INTO cupos_solicitud (solicitud_id, fecha, franja_inicio) ");
    consulta.push_values(unidades, |mut fila, unidad| {
        fila.push_bind(solicitud_id).push_bind(unidad.fecha).push_bind(unidad.franja);
    });
    consulta.build().execute(&mut *conexion).await?;
    Ok(())
}

/// Reemplaza las unidades de una solicitud ya existente (reenvío): borra las anteriores y inserta las nuevas.
/// El llamador ya bloqueó la fila de la solicitud `FOR UPDATE`, así que nadie más toca sus unidades. Los ids se
/// leen primero y se borran por clave primaria: así solo se bloquean filas que existen y no se toma el bloqueo de
/// hueco del índice (ver `insertar_unidades`).
pub async fn reemplazar_unidades(
    conexion: &mut sqlx::MySqlConnection,
    solicitud_id: u64,
    unidades: &[UnidadCupo],
) -> Result<(), ErrorApi> {
    let anteriores: Vec<(u64,)> = sqlx::query_as("SELECT id FROM cupos_solicitud WHERE solicitud_id = ?")
        .bind(solicitud_id)
        .fetch_all(&mut *conexion)
        .await?;
    for (id,) in anteriores {
        sqlx::query("DELETE FROM cupos_solicitud WHERE id = ?").bind(id).execute(&mut *conexion).await?;
    }
    insertar_unidades(conexion, solicitud_id, unidades).await
}

/// Busca una solicitud por id.
pub async fn buscar_por_id<'e, E: sqlx::MySqlExecutor<'e>>(ejecutor: E, id: u64) -> Result<Option<SolicitudFila>, ErrorApi> {
    let fila = sqlx::query_as::<_, SolicitudFila>("SELECT * FROM solicitudes WHERE id = ?")
        .bind(id)
        .fetch_optional(ejecutor)
        .await?;
    Ok(fila)
}

/// Busca una solicitud bloqueando su fila hasta el final de la transacción.
pub async fn buscar_por_id_para_actualizar(
    conexion: &mut sqlx::MySqlConnection,
    id: u64,
) -> Result<Option<SolicitudFila>, ErrorApi> {
    let fila = sqlx::query_as::<_, SolicitudFila>("SELECT * FROM solicitudes WHERE id = ? FOR UPDATE")
        .bind(id)
        .fetch_optional(conexion)
        .await?;
    Ok(fila)
}

/// Solicitudes de una persona, las enviadas más recientemente primero.
pub async fn listar_de_solicitante<'e, E: sqlx::MySqlExecutor<'e>>(
    ejecutor: E,
    solicitante_id: u64,
) -> Result<Vec<SolicitudFila>, ErrorApi> {
    let filas = sqlx::query_as::<_, SolicitudFila>(
        "SELECT * FROM solicitudes WHERE solicitante_id = ? ORDER BY enviada_en DESC, id DESC",
    )
    .bind(solicitante_id)
    .fetch_all(ejecutor)
    .await?;
    Ok(filas)
}

/// Cambia el estado de una solicitud y registra lo que venga en `cambio` (quién decidió, goce, motivo o mensaje).
pub async fn cambiar_estado<'e, E: sqlx::MySqlExecutor<'e>>(
    ejecutor: E,
    id: u64,
    cambio: &CambioDeEstado,
) -> Result<(), ErrorApi> {
    sqlx::query(
        "UPDATE solicitudes SET estado = ?, \
         decidida_supervisor_por = COALESCE(?, decidida_supervisor_por), \
         decidida_rrhh_por = COALESCE(?, decidida_rrhh_por), \
         con_goce = COALESCE(?, con_goce), \
         motivo_rechazo = COALESCE(?, motivo_rechazo), \
         mensaje_devolucion = COALESCE(?, mensaje_devolucion), \
         actualizado_en = UTC_TIMESTAMP(3) WHERE id = ?",
    )
    .bind(cambio.estado.codigo())
    .bind(cambio.decidida_supervisor_por)
    .bind(cambio.decidida_rrhh_por)
    .bind(cambio.con_goce)
    .bind(&cambio.motivo_rechazo)
    .bind(&cambio.mensaje_devolucion)
    .bind(id)
    .execute(ejecutor)
    .await?;
    Ok(())
}

/// Ids de las solicitudes pendientes del departamento que contienen exactamente esa unidad (el día completo solo
/// coincide con día completo y una franja solo con la misma franja). Es una lectura sin bloqueo a propósito: un
/// `JOIN ... FOR UPDATE` bloquearía filas de otros departamentos y rompería el orden de bloqueo. El llamador ya
/// tiene bloqueado el departamento (todo cambio de estado lo exige) y bloquea cada solicitud por su clave primaria.
pub async fn pendientes_con_unidad(
    conexion: &mut sqlx::MySqlConnection,
    departamento_id: u64,
    unidad: UnidadCupo,
    excluir_id: u64,
) -> Result<Vec<u64>, ErrorApi> {
    let filas: Vec<(u64,)> = sqlx::query_as(
        "SELECT s.id FROM solicitudes s JOIN cupos_solicitud c ON c.solicitud_id = s.id \
         WHERE s.departamento_id = ? AND s.estado IN ('pendiente_supervisor', 'pendiente_rrhh') AND s.id <> ? \
         AND c.fecha = ? AND c.franja_inicio <=> ? ORDER BY s.id",
    )
    .bind(departamento_id)
    .bind(excluir_id)
    .bind(unidad.fecha)
    .bind(unidad.franja)
    .fetch_all(conexion)
    .await?;
    Ok(filas.into_iter().map(|(id,)| id).collect())
}

/// Solicitudes pendientes (de supervisor o de RRHH) de una persona, bloqueadas con `FOR UPDATE` hasta el final de
/// la transacción. Es una lectura con bloqueo a propósito: no fija una lectura consistente antes de que el llamador
/// haya bloqueado el departamento, y solo toca filas de esa persona (orden usuario, departamento, solicitudes).
pub async fn pendientes_de_persona_para_actualizar(
    conexion: &mut sqlx::MySqlConnection,
    solicitante_id: u64,
) -> Result<Vec<SolicitudFila>, ErrorApi> {
    let filas = sqlx::query_as::<_, SolicitudFila>(
        "SELECT * FROM solicitudes WHERE solicitante_id = ? AND estado IN ('pendiente_supervisor', 'pendiente_rrhh') \
         ORDER BY id FOR UPDATE",
    )
    .bind(solicitante_id)
    .fetch_all(conexion)
    .await?;
    Ok(filas)
}

/// Solicitudes `pendiente_supervisor` de los departamentos que lidera esa persona (sin las suyas), por orden de envío.
pub async fn pendientes_del_supervisor<'e, E: sqlx::MySqlExecutor<'e>>(
    ejecutor: E,
    supervisor_id: u64,
) -> Result<Vec<SolicitudFila>, ErrorApi> {
    let filas = sqlx::query_as::<_, SolicitudFila>(
        "SELECT s.* FROM solicitudes s JOIN departamentos d ON d.id = s.departamento_id \
         WHERE d.supervisor_id = ? AND s.estado = 'pendiente_supervisor' AND s.solicitante_id <> ? \
         ORDER BY s.enviada_en, s.id",
    )
    .bind(supervisor_id)
    .bind(supervisor_id)
    .fetch_all(ejecutor)
    .await?;
    Ok(filas)
}

/// Solicitudes que decide RRHH: `pendiente_rrhh` y las `pendiente_supervisor` de departamentos sin supervisor
/// o cuyo supervisor es la propia solicitante (no puede decidir sobre la suya).
pub async fn pendientes_de_rrhh<'e, E: sqlx::MySqlExecutor<'e>>(ejecutor: E) -> Result<Vec<SolicitudFila>, ErrorApi> {
    let filas = sqlx::query_as::<_, SolicitudFila>(
        "SELECT s.* FROM solicitudes s JOIN departamentos d ON d.id = s.departamento_id \
         WHERE s.estado = 'pendiente_rrhh' OR (s.estado = 'pendiente_supervisor' AND (d.supervisor_id IS NULL OR d.supervisor_id = s.solicitante_id)) \
         ORDER BY s.enviada_en, s.id",
    )
    .fetch_all(ejecutor)
    .await?;
    Ok(filas)
}

/// Solicitudes activas (pendientes o aprobada) de una persona que tocan el rango `desde`..`hasta`, con sus franjas.
pub async fn activas_de_persona_entre(
    conexion: &mut sqlx::MySqlConnection,
    solicitante_id: u64,
    desde: NaiveDate,
    hasta: NaiveDate,
    excluir: Option<u64>,
) -> Result<Vec<SolicitudActiva>, ErrorApi> {
    let filas: Vec<(u64, String, NaiveDate, NaiveDate)> = sqlx::query_as(
        "SELECT id, tipo, fecha_inicio, fecha_fin FROM solicitudes \
         WHERE solicitante_id = ? AND estado IN ('pendiente_supervisor', 'pendiente_rrhh', 'aprobada') \
         AND fecha_inicio <= ? AND fecha_fin >= ? AND id <> COALESCE(?, 0)",
    )
    .bind(solicitante_id)
    .bind(hasta)
    .bind(desde)
    .bind(excluir)
    .fetch_all(&mut *conexion)
    .await?;
    let mut activas = Vec::new();
    for (id, tipo, fecha_inicio, fecha_fin) in filas {
        let tipo = TipoSolicitud::desde_codigo(&tipo)?;
        let franjas = unidades_de(&mut *conexion, id)
            .await?
            .into_iter()
            .filter_map(|unidad| unidad.franja.map(|franja| (unidad.fecha, franja)))
            .collect();
        activas.push(SolicitudActiva { tipo, fecha_inicio, fecha_fin, franjas });
    }
    Ok(activas)
}

/// Personas distintas con solicitudes aprobadas del departamento, por día completo, entre `desde` y `hasta`.
pub async fn ocupacion_por_dia<'e, E: sqlx::MySqlExecutor<'e>>(
    ejecutor: E,
    departamento_id: u64,
    desde: NaiveDate,
    hasta: NaiveDate,
) -> Result<HashMap<NaiveDate, u32>, ErrorApi> {
    let filas: Vec<(NaiveDate, i64)> = sqlx::query_as(
        "SELECT c.fecha, COUNT(DISTINCT s.solicitante_id) FROM cupos_solicitud c \
         JOIN solicitudes s ON s.id = c.solicitud_id \
         WHERE s.departamento_id = ? AND s.estado = 'aprobada' AND c.franja_inicio IS NULL \
         AND c.fecha BETWEEN ? AND ? GROUP BY c.fecha",
    )
    .bind(departamento_id)
    .bind(desde)
    .bind(hasta)
    .fetch_all(ejecutor)
    .await?;
    Ok(filas.into_iter().map(|(fecha, personas)| (fecha, u32::try_from(personas).unwrap_or(u32::MAX))).collect())
}

/// Personas distintas con solicitudes aprobadas del departamento, por franja de 30 minutos, entre `desde` y `hasta`.
pub async fn ocupacion_por_franja<'e, E: sqlx::MySqlExecutor<'e>>(
    ejecutor: E,
    departamento_id: u64,
    desde: NaiveDate,
    hasta: NaiveDate,
) -> Result<HashMap<(NaiveDate, NaiveTime), u32>, ErrorApi> {
    let filas: Vec<(NaiveDate, NaiveTime, i64)> = sqlx::query_as(
        "SELECT c.fecha, c.franja_inicio, COUNT(DISTINCT s.solicitante_id) FROM cupos_solicitud c \
         JOIN solicitudes s ON s.id = c.solicitud_id \
         WHERE s.departamento_id = ? AND s.estado = 'aprobada' AND c.franja_inicio IS NOT NULL \
         AND c.fecha BETWEEN ? AND ? GROUP BY c.fecha, c.franja_inicio",
    )
    .bind(departamento_id)
    .bind(desde)
    .bind(hasta)
    .fetch_all(ejecutor)
    .await?;
    Ok(filas
        .into_iter()
        .map(|(fecha, franja, personas)| ((fecha, franja), u32::try_from(personas).unwrap_or(u32::MAX)))
        .collect())
}

/// Unidades de cupo guardadas de una solicitud, en orden de fecha y franja.
pub async fn unidades_de<'e, E: sqlx::MySqlExecutor<'e>>(
    ejecutor: E,
    solicitud_id: u64,
) -> Result<Vec<UnidadCupo>, ErrorApi> {
    let filas: Vec<(NaiveDate, Option<NaiveTime>)> = sqlx::query_as(
        "SELECT fecha, franja_inicio FROM cupos_solicitud WHERE solicitud_id = ? ORDER BY fecha, franja_inicio",
    )
    .bind(solicitud_id)
    .fetch_all(ejecutor)
    .await?;
    Ok(filas.into_iter().map(|(fecha, franja)| UnidadCupo { fecha, franja }).collect())
}

/// Id y nombre completo de una persona.
pub async fn resumen_de_persona<'e, E: sqlx::MySqlExecutor<'e>>(
    ejecutor: E,
    usuario_id: u64,
) -> Result<Option<PersonaResumen>, ErrorApi> {
    let resumen = sqlx::query_as::<_, PersonaResumen>(
        "SELECT id, CONCAT(nombre, ' ', apellido) AS nombre_completo FROM usuarios WHERE id = ?",
    )
    .bind(usuario_id)
    .fetch_optional(ejecutor)
    .await?;
    Ok(resumen)
}
