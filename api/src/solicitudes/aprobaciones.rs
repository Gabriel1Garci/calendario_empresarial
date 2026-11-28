//! Patrón Servicio de dominio (verificación de cupos): decide si una solicitud cabe en el departamento y la
//! pasa a aprobada. Lo usan la autoaprobación de RRHH al pedir y (tarea 3) las bandejas de aprobación.

use serde_json::json;

use crate::auditoria::{self, EventoAuditoria};
use crate::departamentos::modelo::Departamento;
use crate::error::ErrorApi;
use crate::solicitudes::modelo::SolicitudFila;
use crate::solicitudes::reglas::{
    mensaje_cupo_lleno_al_aprobar, primera_unidad_llena, EstadoSolicitud, UnidadCupo,
};
use crate::solicitudes::repo;

/// Primera unidad (en orden de fecha y franja) que ya alcanzó el límite del departamento: los días completos
/// contra `limite_por_dia` y las franjas contra `limite_por_hora` (dos contadores independientes).
/// Solo cuentan las solicitudes ya aprobadas, así que una solicitud pendiente nunca se cuenta a sí misma.
pub async fn primera_unidad_llena_del_departamento(
    conexion: &mut sqlx::MySqlConnection,
    departamento: &Departamento,
    unidades: &[UnidadCupo],
) -> Result<Option<UnidadCupo>, ErrorApi> {
    let (Some(desde), Some(hasta)) = (
        unidades.iter().map(|unidad| unidad.fecha).min(),
        unidades.iter().map(|unidad| unidad.fecha).max(),
    ) else {
        return Ok(None);
    };
    let (por_franja, por_dia): (Vec<UnidadCupo>, Vec<UnidadCupo>) =
        unidades.iter().copied().partition(|unidad| unidad.franja.is_some());
    let llena_de_dia = if por_dia.is_empty() {
        None
    } else {
        let ocupacion = repo::ocupacion_por_dia(&mut *conexion, departamento.id, desde, hasta).await?;
        let ocupacion = ocupacion.into_iter().map(|(fecha, personas)| (UnidadCupo { fecha, franja: None }, personas)).collect();
        primera_unidad_llena(&por_dia, &ocupacion, departamento.limite_por_dia)
    };
    let llena_de_franja = if por_franja.is_empty() {
        None
    } else {
        let ocupacion = repo::ocupacion_por_franja(&mut *conexion, departamento.id, desde, hasta).await?;
        let ocupacion = ocupacion
            .into_iter()
            .map(|((fecha, franja), personas)| (UnidadCupo { fecha, franja: Some(franja) }, personas))
            .collect();
        primera_unidad_llena(&por_franja, &ocupacion, departamento.limite_por_hora)
    };
    Ok([llena_de_dia, llena_de_franja].into_iter().flatten().min_by_key(|unidad| (unidad.fecha, unidad.franja)))
}

/// Aprueba la solicitud dentro de la transacción del llamador: verifica el cupo de sus unidades (409 `cupo_lleno`),
/// la pasa a `aprobada`, registra quién la aprobó y audita `solicitud_aprobada`.
/// El llamador ya bloqueó el departamento y la solicitud (orden usuario, departamento, solicitudes).
pub async fn aprobar_en_transaccion(
    conexion: &mut sqlx::MySqlConnection,
    actor_id: u64,
    ip: Option<String>,
    solicitud: &SolicitudFila,
    departamento: &Departamento,
    autoaprobada: bool,
) -> Result<(), ErrorApi> {
    let unidades = repo::unidades_de(&mut *conexion, solicitud.id).await?;
    if let Some(unidad) = primera_unidad_llena_del_departamento(conexion, departamento, &unidades).await? {
        return Err(ErrorApi::Conflicto { codigo: "cupo_lleno", mensaje: mensaje_cupo_lleno_al_aprobar(unidad) });
    }
    repo::cambiar_estado(&mut *conexion, solicitud.id, EstadoSolicitud::Aprobada, Some(actor_id)).await?;
    // La devolución automática se agrega en la tarea 3
    auditoria::registrar(
        conexion,
        EventoAuditoria {
            usuario_id: Some(actor_id),
            en_nombre_de: None,
            accion: "solicitud_aprobada",
            entidad: "solicitud",
            entidad_id: Some(solicitud.id.to_string()),
            valor_anterior: Some(json!({"estado": solicitud.estado.codigo()})),
            valor_nuevo: Some(json!({"estado": EstadoSolicitud::Aprobada.codigo(), "autoaprobada": autoaprobada})),
            ip,
        },
    )
    .await
}
