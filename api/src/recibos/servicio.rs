//! Patrón Capa de servicio: lee los recibos propios de planillas cerradas. Nunca recalcula: arma el mismo `Recibo` que
//! la planilla con lo guardado. Un recibo ajeno o de una planilla en borrador se responde igual que uno inexistente.

use crate::error::ErrorApi;
use crate::estado::EstadoApp;
use crate::planilla::modelo::{Recibo, ReciboDeLista};
use crate::planilla::presentacion::{armar_recibo, resumen_de};
use crate::planilla::repo;
use crate::usuarios::modelo::Usuario;

/// Recibos cerrados de la persona de la sesión, los más recientes primero.
pub async fn mios(estado: &EstadoApp, actor: &Usuario) -> Result<Vec<ReciboDeLista>, ErrorApi> {
    let mut conexion = estado.pool.acquire().await?;
    let filas = repo::recibos_cerrados_de_persona(&mut conexion, actor.id).await?;
    Ok(filas
        .into_iter()
        .map(|fila| ReciboDeLista {
            id: fila.recibo_id,
            planilla: resumen_de(&fila.planilla),
            neto: fila.neto,
            cerrada_en: fila.cerrada_en,
        })
        .collect())
}

/// Un recibo propio; 404 si no existe, es de otra persona o su planilla sigue en borrador.
pub async fn uno(estado: &EstadoApp, actor: &Usuario, recibo_id: u64) -> Result<Recibo, ErrorApi> {
    let mut conexion = estado.pool.acquire().await?;
    let planilla_id =
        repo::planilla_cerrada_de_recibo(&mut conexion, recibo_id, actor.id).await?.ok_or(ErrorApi::NoEncontrado)?;
    let planilla = repo::buscar_planilla(&mut conexion, planilla_id).await?.ok_or(ErrorApi::NoEncontrado)?;
    armar_recibo(&mut conexion, &planilla, actor.id).await
}
