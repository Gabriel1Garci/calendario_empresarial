//! Patrón Repositorio (solo lectura): el SQL de la consulta de auditoría. Los filtros se agregan con `QueryBuilder`
//! y todo valor va con `bind`; el mismo `WHERE` sirve para contar y para traer la página.

use chrono::NaiveDateTime;
use sqlx::{MySqlPool, QueryBuilder};

use crate::auditoria::modelo::{FilaEvento, PersonaConRol};
use crate::error::ErrorApi;

/// Filtros ya validados y convertidos: fechas en UTC y acciones de la categoría pedida.
pub struct FiltrosAuditoria {
    pub persona_id: Option<u64>,
    pub acciones: Option<Vec<&'static str>>,
    /// Instante UTC desde el cual se incluyen eventos.
    pub desde_utc: Option<NaiveDateTime>,
    /// Instante UTC desde el cual ya no se incluyen eventos (límite exclusivo).
    pub hasta_utc_exclusivo: Option<NaiveDateTime>,
    /// Excluye todo evento que toque a un usuario Admin (para RRHH).
    pub ocultar_admin: bool,
}

/// Desde `auditoria` con el actor y la persona representada; los `LEFT JOIN` conservan los eventos del sistema.
const DESDE_EVENTOS: &str = " FROM auditoria a \
     LEFT JOIN usuarios actor ON actor.id = a.usuario_id \
     LEFT JOIN usuarios representada ON representada.id = a.en_nombre_de WHERE 1 = 1";

/// Agrega al `WHERE` cada filtro presente.
fn agregar_filtros(consulta: &mut QueryBuilder<'_, sqlx::MySql>, filtros: &FiltrosAuditoria) {
    if let Some(persona_id) = filtros.persona_id {
        consulta.push(" AND (a.usuario_id = ").push_bind(persona_id);
        consulta.push(" OR a.en_nombre_de = ").push_bind(persona_id);
        consulta.push(" OR (a.entidad = 'usuario' AND a.entidad_id = ").push_bind(persona_id.to_string()).push("))");
    }
    if let Some(acciones) = &filtros.acciones {
        consulta.push(" AND a.accion IN (");
        let mut separado = consulta.separated(", ");
        for accion in acciones {
            separado.push_bind(*accion);
        }
        consulta.push(")");
    }
    if let Some(desde) = filtros.desde_utc {
        consulta.push(" AND a.creado_en >= ").push_bind(desde);
    }
    if let Some(hasta) = filtros.hasta_utc_exclusivo {
        consulta.push(" AND a.creado_en < ").push_bind(hasta);
    }
    if filtros.ocultar_admin {
        // Se usa EXISTS (nunca da NULL) porque `entidad_id IN (...)` da NULL cuando `entidad_id` es NULL (login fallido de
        // un correo inexistente) y `NOT (... OR NULL)` descartaría ese evento. El id se convierte a texto con la misma
        // colación de la columna para no depender de la colación de la conexión.
        consulta.push(
            " AND NOT (COALESCE(actor.rol = 'admin', FALSE) \
             OR COALESCE(representada.rol = 'admin', FALSE) \
             OR (a.entidad = 'usuario' AND EXISTS (SELECT 1 FROM usuarios admin_usuario \
                 WHERE admin_usuario.rol = 'admin' \
                 AND a.entidad_id = CONVERT(admin_usuario.id, CHAR CHARACTER SET utf8mb4) COLLATE utf8mb4_unicode_ci)))",
        );
    }
}

/// Cuenta los eventos que cumplen los filtros.
pub async fn contar_eventos(pool: &MySqlPool, filtros: &FiltrosAuditoria) -> Result<u64, ErrorApi> {
    let mut consulta = QueryBuilder::new("SELECT COUNT(*)");
    consulta.push(DESDE_EVENTOS);
    agregar_filtros(&mut consulta, filtros);
    let (total,): (i64,) = consulta.build_query_as().fetch_one(pool).await?;
    Ok(u64::try_from(total).unwrap_or(0))
}

/// Trae una página de eventos, del más reciente al más antiguo (por `id` descendente).
pub async fn listar_eventos(
    pool: &MySqlPool,
    filtros: &FiltrosAuditoria,
    limite: u64,
    desplazamiento: u64,
) -> Result<Vec<FilaEvento>, ErrorApi> {
    let mut consulta = QueryBuilder::new(
        "SELECT a.id, a.creado_en, a.accion, a.entidad, a.entidad_id, a.ip, a.valor_anterior, a.valor_nuevo, \
         actor.id AS actor_id, CONCAT(actor.nombre, ' ', actor.apellido) AS actor_nombre, \
         CAST(actor.rol AS CHAR) AS actor_rol, \
         representada.id AS en_nombre_de_id, CONCAT(representada.nombre, ' ', representada.apellido) AS en_nombre_de_nombre",
    );
    consulta.push(DESDE_EVENTOS);
    agregar_filtros(&mut consulta, filtros);
    consulta.push(" ORDER BY a.id DESC LIMIT ").push_bind(limite).push(" OFFSET ").push_bind(desplazamiento);
    Ok(consulta.build_query_as::<FilaEvento>().fetch_all(pool).await?)
}

/// Todos los usuarios (activos o no) por apellido y nombre; sin `incluir_admins`, los Admin no salen.
pub async fn listar_personas(pool: &MySqlPool, incluir_admins: bool) -> Result<Vec<PersonaConRol>, ErrorApi> {
    Ok(sqlx::query_as::<_, PersonaConRol>(
        "SELECT id, CONCAT(nombre, ' ', apellido) AS nombre_completo, CAST(rol AS CHAR) AS rol FROM usuarios \
         WHERE (? OR rol <> 'admin') ORDER BY apellido, nombre, id",
    )
    .bind(incluir_admins)
    .fetch_all(pool)
    .await?)
}
