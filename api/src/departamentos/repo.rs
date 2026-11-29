//! Patrón Repositorio: único lugar con el SQL de `departamentos` y `horarios_base` (y de los candidatos a supervisor);
//! el resto del código pide datos por función.

use chrono::{NaiveDate, NaiveTime};
use sqlx::mysql::MySqlDatabaseError;

use crate::departamentos::modelo::{Departamento, HorarioBaseFila, SupervisorResumen};
use crate::departamentos::reglas::{OcupacionDia, OcupacionFranja};
use crate::error::ErrorApi;

/// Traduce el error 1062 (clave única repetida) de MariaDB a 409, según la clave violada.
/// Se confía en la base y no en una consulta previa porque entre "consultar" y "guardar" otra petición podría colarse.
fn traducir_error_de_unicidad(error: sqlx::Error) -> ErrorApi {
    let Some(error_mysql) = error.as_database_error().and_then(|e| e.try_downcast_ref::<MySqlDatabaseError>()) else {
        return ErrorApi::from(error);
    };
    if error_mysql.number() != 1062 {
        return ErrorApi::from(error);
    }
    // El mensaje es "Duplicate entry '<valor>' for key '<clave>'"; se mira solo lo posterior al último "for key".
    let clave = error_mysql.message().rsplit_once("for key").map(|(_, clave)| clave.to_string()).unwrap_or_default();
    if clave.contains("supervisor_id") {
        ErrorApi::Conflicto {
            codigo: "supervisor_ocupado",
            mensaje: "Esa persona ya supervisa otro departamento.".into(),
        }
    } else if clave.contains("nombre") {
        ErrorApi::Conflicto {
            codigo: "departamento_duplicado",
            mensaje: "Ya existe un departamento con ese nombre.".into(),
        }
    } else {
        ErrorApi::from(error)
    }
}

/// Lista todos los departamentos ordenados por nombre.
pub async fn listar<'e, E: sqlx::MySqlExecutor<'e>>(ejecutor: E) -> Result<Vec<Departamento>, ErrorApi> {
    let departamentos = sqlx::query_as::<_, Departamento>("SELECT * FROM departamentos ORDER BY nombre")
        .fetch_all(ejecutor)
        .await?;
    Ok(departamentos)
}

/// Busca un departamento por id.
pub async fn buscar_por_id<'e, E: sqlx::MySqlExecutor<'e>>(
    ejecutor: E,
    id: u64,
) -> Result<Option<Departamento>, ErrorApi> {
    let departamento = sqlx::query_as::<_, Departamento>("SELECT * FROM departamentos WHERE id = ?")
        .bind(id)
        .fetch_optional(ejecutor)
        .await?;
    Ok(departamento)
}

/// Busca un departamento bloqueando su fila hasta el final de la transacción.
pub async fn buscar_por_id_para_actualizar(
    conexion: &mut sqlx::MySqlConnection,
    id: u64,
) -> Result<Option<Departamento>, ErrorApi> {
    let departamento = sqlx::query_as::<_, Departamento>("SELECT * FROM departamentos WHERE id = ? FOR UPDATE")
        .bind(id)
        .fetch_optional(conexion)
        .await?;
    Ok(departamento)
}

/// Inserta un departamento sin supervisor y con los cupos por defecto (1 y 1); devuelve su id.
pub async fn insertar<'e, E: sqlx::MySqlExecutor<'e>>(ejecutor: E, nombre: &str) -> Result<u64, ErrorApi> {
    let resultado = sqlx::query(
        "INSERT INTO departamentos (nombre, limite_por_dia, limite_por_hora, creado_en, actualizado_en) \
         VALUES (?, 1, 1, UTC_TIMESTAMP(3), UTC_TIMESTAMP(3))",
    )
    .bind(nombre)
    .execute(ejecutor)
    .await
    .map_err(traducir_error_de_unicidad)?;
    Ok(resultado.last_insert_id())
}

/// Guarda el nombre y el supervisor (o ninguno) de un departamento.
pub async fn actualizar_nombre_y_supervisor<'e, E: sqlx::MySqlExecutor<'e>>(
    ejecutor: E,
    id: u64,
    nombre: &str,
    supervisor_id: Option<u64>,
) -> Result<(), ErrorApi> {
    sqlx::query("UPDATE departamentos SET nombre = ?, supervisor_id = ?, actualizado_en = UTC_TIMESTAMP(3) WHERE id = ?")
        .bind(nombre)
        .bind(supervisor_id)
        .bind(id)
        .execute(ejecutor)
        .await
        .map_err(traducir_error_de_unicidad)?;
    Ok(())
}

/// Guarda los cupos de ausencia simultánea de un departamento.
pub async fn actualizar_limites<'e, E: sqlx::MySqlExecutor<'e>>(
    ejecutor: E,
    id: u64,
    limite_por_dia: u32,
    limite_por_hora: u32,
) -> Result<(), ErrorApi> {
    sqlx::query(
        "UPDATE departamentos SET limite_por_dia = ?, limite_por_hora = ?, actualizado_en = UTC_TIMESTAMP(3) WHERE id = ?",
    )
    .bind(limite_por_dia)
    .bind(limite_por_hora)
    .bind(id)
    .execute(ejecutor)
    .await?;
    Ok(())
}

/// Horario base que rige en `fecha`: la fila más reciente con `vigente_desde <= fecha`. Lo usan las rebanadas 2 a 6.
pub async fn horario_vigente<'e, E: sqlx::MySqlExecutor<'e>>(
    ejecutor: E,
    departamento_id: u64,
    fecha: NaiveDate,
) -> Result<Option<HorarioBaseFila>, ErrorApi> {
    let horario = sqlx::query_as::<_, HorarioBaseFila>(
        "SELECT departamento_id, vigente_desde, dias_laborables, hora_entrada, hora_salida, almuerzo_minutos \
         FROM horarios_base WHERE departamento_id = ? AND vigente_desde <= ? \
         ORDER BY vigente_desde DESC LIMIT 1",
    )
    .bind(departamento_id)
    .bind(fecha)
    .fetch_optional(ejecutor)
    .await?;
    Ok(horario)
}

/// Todos los horarios base de un departamento, del más antiguo al más reciente (por `vigente_desde`).
pub async fn horarios_del_departamento<'e, E: sqlx::MySqlExecutor<'e>>(
    ejecutor: E,
    departamento_id: u64,
) -> Result<Vec<HorarioBaseFila>, ErrorApi> {
    let horarios = sqlx::query_as::<_, HorarioBaseFila>(
        "SELECT departamento_id, vigente_desde, dias_laborables, hora_entrada, hora_salida, almuerzo_minutos \
         FROM horarios_base WHERE departamento_id = ? ORDER BY vigente_desde",
    )
    .bind(departamento_id)
    .fetch_all(ejecutor)
    .await?;
    Ok(horarios)
}

/// Guarda el horario que rige desde `vigente_desde`; si ya había uno para esa fecha, lo reemplaza.
pub async fn guardar_horario<'e, E: sqlx::MySqlExecutor<'e>>(
    ejecutor: E,
    departamento_id: u64,
    vigente_desde: NaiveDate,
    dias_laborables: &str,
    hora_entrada: NaiveTime,
    hora_salida: NaiveTime,
    almuerzo_minutos: u32,
) -> Result<(), ErrorApi> {
    sqlx::query(
        "INSERT INTO horarios_base \
         (departamento_id, vigente_desde, dias_laborables, hora_entrada, hora_salida, almuerzo_minutos, creado_en) \
         VALUES (?, ?, ?, ?, ?, ?, UTC_TIMESTAMP(3)) \
         ON DUPLICATE KEY UPDATE dias_laborables = VALUES(dias_laborables), hora_entrada = VALUES(hora_entrada), \
         hora_salida = VALUES(hora_salida), almuerzo_minutos = VALUES(almuerzo_minutos)",
    )
    .bind(departamento_id)
    .bind(vigente_desde)
    .bind(dias_laborables)
    .bind(hora_entrada)
    .bind(hora_salida)
    .bind(almuerzo_minutos)
    .execute(ejecutor)
    .await?;
    Ok(())
}

/// Cuenta los usuarios activos de un departamento. El Admin administra el sistema y no
/// cuenta como colaborador, así que no suma.
pub async fn contar_personas_activas<'e, E: sqlx::MySqlExecutor<'e>>(
    ejecutor: E,
    departamento_id: u64,
) -> Result<u64, ErrorApi> {
    let (total,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM usuarios WHERE departamento_id = ? AND activo = TRUE AND rol <> 'admin'",
    )
    .bind(departamento_id)
    .fetch_one(ejecutor)
    .await?;
    Ok(u64::try_from(total).unwrap_or(0))
}

/// Nombre completo de un usuario, para mostrarlo como supervisor.
pub async fn resumen_de_supervisor<'e, E: sqlx::MySqlExecutor<'e>>(
    ejecutor: E,
    usuario_id: u64,
) -> Result<Option<SupervisorResumen>, ErrorApi> {
    let resumen = sqlx::query_as::<_, SupervisorResumen>(
        "SELECT id, CONCAT(nombre, ' ', apellido) AS nombre_completo FROM usuarios WHERE id = ?",
    )
    .bind(usuario_id)
    .fetch_optional(ejecutor)
    .await?;
    Ok(resumen)
}

/// Usuarios activos con rol `supervisor` que pertenecen al departamento, ordenados por nombre.
pub async fn candidatos_a_supervisor<'e, E: sqlx::MySqlExecutor<'e>>(
    ejecutor: E,
    departamento_id: u64,
) -> Result<Vec<SupervisorResumen>, ErrorApi> {
    let candidatos = sqlx::query_as::<_, SupervisorResumen>(
        "SELECT id, CONCAT(nombre, ' ', apellido) AS nombre_completo FROM usuarios \
         WHERE departamento_id = ? AND rol = 'supervisor' AND activo = TRUE ORDER BY nombre, apellido, id",
    )
    .bind(departamento_id)
    .fetch_all(ejecutor)
    .await?;
    Ok(candidatos)
}

/// Ausencias aprobadas desde `desde`, por día y por franja, para no bajar los cupos por debajo de ellas.
/// Cuenta personas distintas por unidad (`cupos_solicitud`) solo de solicitudes `aprobada` de este departamento.
/// Dependencia en un solo sentido: `solicitudes` ya usa `departamentos`, así que aquí se consulta la tabla con SQL
/// propio en vez de llamar a `solicitudes::repo` (que crearía un ciclo entre módulos).
pub async fn ocupacion_aprobada_futura(
    conexion: &mut sqlx::MySqlConnection,
    departamento_id: u64,
    desde: NaiveDate,
) -> Result<(Vec<OcupacionDia>, Vec<OcupacionFranja>), ErrorApi> {
    let filas: Vec<(NaiveDate, Option<NaiveTime>, i64)> = sqlx::query_as(
        "SELECT c.fecha, c.franja_inicio, COUNT(DISTINCT s.solicitante_id) FROM cupos_solicitud c \
         JOIN solicitudes s ON s.id = c.solicitud_id \
         WHERE s.departamento_id = ? AND s.estado = 'aprobada' AND c.fecha >= ? \
         GROUP BY c.fecha, c.franja_inicio ORDER BY c.fecha, c.franja_inicio",
    )
    .bind(departamento_id)
    .bind(desde)
    .fetch_all(&mut *conexion)
    .await?;
    let mut dias = Vec::new();
    let mut franjas = Vec::new();
    for (fecha, franja, personas) in filas {
        let personas = u32::try_from(personas).unwrap_or(u32::MAX);
        match franja {
            None => dias.push(OcupacionDia { fecha, personas }),
            Some(inicio) => franjas.push(OcupacionFranja { fecha, inicio, personas }),
        }
    }
    Ok((dias, franjas))
}

/// Si el usuario lidera un departamento, le quita el supervisor y devuelve el id de ese departamento.
pub async fn quitar_supervisor(
    conexion: &mut sqlx::MySqlConnection,
    usuario_id: u64,
) -> Result<Option<u64>, ErrorApi> {
    let fila: Option<(u64,)> = sqlx::query_as("SELECT id FROM departamentos WHERE supervisor_id = ? FOR UPDATE")
        .bind(usuario_id)
        .fetch_optional(&mut *conexion)
        .await?;
    let Some((departamento_id,)) = fila else {
        return Ok(None);
    };
    sqlx::query("UPDATE departamentos SET supervisor_id = NULL, actualizado_en = UTC_TIMESTAMP(3) WHERE id = ?")
        .bind(departamento_id)
        .execute(&mut *conexion)
        .await?;
    Ok(Some(departamento_id))
}
