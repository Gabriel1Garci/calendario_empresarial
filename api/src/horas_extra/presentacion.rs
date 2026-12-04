//! Patrón Ensamblador de DTO: arma los `HorasExtra` que ve el cliente. Un registro pendiente se calcula al consultar
//! con lo vigente; uno confirmado muestra sus tramos congelados; uno rechazado no lleva desglose. Pendiente y
//! confirmado se ven igual: los decimales se normalizan y el monto se redondea igual en ambos. No depende de `servicio`.

use rust_decimal::Decimal;

use super::calculo::{redondear_a_centavos, Tramo};
use super::desglose::{cargar_contexto, Contexto, DatosDelRegistro};
use super::modelo::{DesglosePublico, HorasExtra, HorasExtraFila, TramoFila, TramoPublico};
use super::reglas::{
    advertencias_de, codigo_de_periodo, codigo_de_tipo_dia, periodo_desde_codigo, tipo_de_dia_desde_codigo,
    EstadoHorasExtra,
};
use super::repo;
use crate::error::ErrorApi;
use crate::incidencias::modelo::{DepartamentoResumen, PersonaResumen};

/// Horas para mostrar: redondeadas a 4 decimales y normalizadas (1.3333333333 se ve 1.3333; 3.0000 se ve 3).
fn horas_para_mostrar(horas: Decimal) -> Decimal {
    horas.round_dp(4).normalize()
}

/// Desglose para el cliente: decimales normalizados y montos solo si se conoce el valor de la hora.
fn desglose_publico(tramos: Vec<Tramo>, con_monto: bool) -> DesglosePublico {
    let advertencias = advertencias_de(&tramos);
    let total_horas: Decimal = tramos.iter().map(|tramo| tramo.horas).sum();
    let total_monto = con_monto.then(|| redondear_a_centavos(tramos.iter().map(|tramo| tramo.monto).sum()));
    let tramos = tramos
        .into_iter()
        .map(|tramo| TramoPublico {
            fecha: tramo.fecha,
            inicio: tramo.inicio,
            fin: tramo.fin,
            horas: horas_para_mostrar(tramo.horas),
            periodo: codigo_de_periodo(tramo.periodo),
            tipo_dia: codigo_de_tipo_dia(tramo.tipo_dia),
            factor_art33: tramo.factor_art33.normalize(),
            recargo_dia: tramo.recargo_dia.normalize(),
            excede_tope: tramo.excede_tope,
            factor_total: tramo.factor_total.normalize(),
            monto: con_monto.then_some(tramo.monto),
        })
        .collect();
    DesglosePublico { tramos, total_horas: horas_para_mostrar(total_horas), total_monto, advertencias }
}

/// Convierte un tramo guardado en un tramo de cálculo, con el monto de hoy (valor de la hora actual).
fn tramo_congelado(fila: TramoFila, valor_hora: Decimal) -> Result<Tramo, ErrorApi> {
    let desconocido = |que: &str, codigo: &str| ErrorApi::Interno(anyhow::anyhow!("{que} guardado desconocido: {codigo}"));
    Ok(Tramo {
        fecha: fila.fecha,
        inicio: fila.inicio,
        fin: fila.fin,
        horas: fila.horas,
        periodo: periodo_desde_codigo(&fila.periodo).ok_or_else(|| desconocido("período", &fila.periodo))?,
        tipo_dia: tipo_de_dia_desde_codigo(&fila.tipo_dia).ok_or_else(|| desconocido("tipo de día", &fila.tipo_dia))?,
        factor_art33: fila.factor_art33,
        recargo_dia: fila.recargo_dia,
        excede_tope: fila.excede_tope,
        factor_total: fila.factor_total,
        monto: redondear_a_centavos(fila.horas * valor_hora * fila.factor_total),
    })
}

/// Desglose de un registro confirmado a partir de sus tramos guardados.
fn desglose_confirmado(
    contexto: &Contexto,
    datos: &DatosDelRegistro,
    guardados: Vec<TramoFila>,
) -> Result<DesglosePublico, ErrorApi> {
    let valor_hora = contexto.valor_hora_de(datos);
    let tramos = guardados
        .into_iter()
        .map(|fila| tramo_congelado(fila, valor_hora.unwrap_or(Decimal::ZERO)))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(desglose_publico(tramos, valor_hora.is_some()))
}

/// Desglose de un registro pendiente calculado con lo vigente; `None` si el departamento no tenía horario ese día.
fn desglose_pendiente(contexto: &Contexto, datos: &DatosDelRegistro) -> Result<Option<DesglosePublico>, ErrorApi> {
    let con_monto = contexto.valor_hora_de(datos).is_some();
    Ok(contexto.calcular(datos)?.map(|tramos| desglose_publico(tramos, con_monto)))
}

/// Arma los registros para el cliente: horarios, feriados, recargos, horas confirmadas y tramos guardados se piden
/// una vez para toda la lista (y no una vez por registro).
pub async fn armar_publicas(
    conexion: &mut sqlx::MySqlConnection,
    filas: Vec<HorasExtraFila>,
) -> Result<Vec<HorasExtra>, ErrorApi> {
    let datos: Vec<DatosDelRegistro> =
        filas.iter().filter(|fila| fila.estado != EstadoHorasExtra::Rechazada).map(DatosDelRegistro::from).collect();
    let contexto = cargar_contexto(&mut *conexion, &datos).await?;
    let confirmadas: Vec<u64> =
        filas.iter().filter(|fila| fila.estado == EstadoHorasExtra::Confirmada).map(|fila| fila.id).collect();
    let mut guardados = repo::tramos_de(&mut *conexion, &confirmadas).await?;
    filas
        .into_iter()
        .map(|fila| {
            let datos = DatosDelRegistro::from(&fila);
            let desglose = match fila.estado {
                EstadoHorasExtra::Rechazada => None,
                EstadoHorasExtra::Confirmada => {
                    Some(desglose_confirmado(&contexto, &datos, guardados.remove(&fila.id).unwrap_or_default())?)
                }
                EstadoHorasExtra::PendienteSupervisor | EstadoHorasExtra::PendienteRrhh => {
                    desglose_pendiente(&contexto, &datos)?
                }
            };
            Ok(HorasExtra {
                id: fila.id,
                persona: PersonaResumen { id: fila.persona_id, nombre_completo: fila.persona_nombre },
                departamento: DepartamentoResumen { id: fila.departamento_id, nombre: fila.departamento_nombre },
                inicio: fila.inicio,
                fin: fila.fin,
                comentario: fila.comentario,
                estado: fila.estado,
                motivo_rechazo: fila.motivo_rechazo,
                desglose,
                registrada_en: fila.creado_en,
            })
        })
        .collect()
}

/// Arma un solo registro para el cliente.
pub async fn armar_publica(conexion: &mut sqlx::MySqlConnection, fila: HorasExtraFila) -> Result<HorasExtra, ErrorApi> {
    let mut armadas = armar_publicas(conexion, vec![fila]).await?;
    armadas.pop().ok_or_else(|| ErrorApi::Interno(anyhow::anyhow!("no se pudo armar el registro de horas extra")))
}
