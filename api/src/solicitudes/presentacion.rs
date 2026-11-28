//! Patrón Ensamblador de DTO: arma la `SolicitudPublica` que ve el cliente a partir de la fila de la base.
//! No depende de `servicio` ni de `aprobaciones`.

use rust_decimal::Decimal;

use crate::catalogos;
use crate::departamentos::reglas::hora_a_texto;
use crate::departamentos::repo as repo_departamentos;
use crate::error::ErrorApi;
use crate::solicitudes::modelo::{DepartamentoResumen, SolicitudFila, SolicitudPublica, TipoPermisoResumen};
use crate::solicitudes::reglas::TipoSolicitud;
use crate::solicitudes::repo;

/// Cada franja de un permiso por horas dura media hora.
const DECIMOS_DE_HORA_POR_FRANJA: i64 = 5;

/// Arma la solicitud para el cliente: quién pide, su departamento, el tipo de permiso, los días y las horas.
pub async fn armar_publica(conexion: &mut sqlx::MySqlConnection, fila: SolicitudFila) -> Result<SolicitudPublica, ErrorApi> {
    let solicitante = repo::resumen_de_persona(&mut *conexion, fila.solicitante_id)
        .await?
        .ok_or_else(|| ErrorApi::Interno(anyhow::anyhow!("la solicitud {} no tiene solicitante", fila.id)))?;
    let departamento = repo_departamentos::buscar_por_id(&mut *conexion, fila.departamento_id)
        .await?
        .ok_or_else(|| ErrorApi::Interno(anyhow::anyhow!("la solicitud {} no tiene departamento", fila.id)))?;
    let tipo_permiso = match fila.tipo_permiso_id {
        Some(id) => catalogos::repo::buscar_tipo(&mut *conexion, id)
            .await?
            .map(|tipo| TipoPermisoResumen { id: tipo.id, nombre: tipo.nombre }),
        None => None,
    };
    let unidades = repo::unidades_de(&mut *conexion, fila.id).await?;
    let franjas = unidades.iter().filter(|unidad| unidad.franja.is_some()).count();
    let dias_de_cupo = u32::try_from(unidades.len() - franjas).unwrap_or(u32::MAX);
    let horas = (fila.tipo == TipoSolicitud::PermisoHoras)
        .then(|| Decimal::new(i64::try_from(franjas).unwrap_or(0) * DECIMOS_DE_HORA_POR_FRANJA, 1).normalize());
    Ok(SolicitudPublica {
        id: fila.id,
        solicitante,
        departamento: DepartamentoResumen { id: departamento.id, nombre: departamento.nombre },
        tipo: fila.tipo,
        tipo_permiso,
        fecha_inicio: fila.fecha_inicio,
        fecha_fin: fila.fecha_fin,
        hora_inicio: fila.hora_inicio.map(hora_a_texto),
        hora_fin: fila.hora_fin.map(hora_a_texto),
        comentario: fila.comentario,
        estado: fila.estado,
        con_goce: fila.con_goce,
        motivo_rechazo: fila.motivo_rechazo,
        mensaje_devolucion: fila.mensaje_devolucion,
        dias_de_cupo,
        horas,
        enviada_en: fila.enviada_en,
    })
}
