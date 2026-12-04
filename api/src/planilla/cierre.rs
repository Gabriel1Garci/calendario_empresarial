//! Patrón Capa de servicio: bonos de un borrador y cierre inmutable de la planilla. Orden de bloqueo: planilla
//! (`FOR UPDATE`) y luego usuarios por id ascendente. Cada operación despacha por tipo de planilla (quincena o XIII
//! mes) con un `match`; el sellado final del cierre es común a los dos tipos.

use std::collections::HashSet;

use rust_decimal::Decimal;
use serde_json::{Value, json};

use super::configuracion::ConfiguracionPlanilla;
use super::decimo_servicio::{partida_de, recalcular_borrador as recalcular_decimo};
use super::modelo::{BonoFila, CambiosBono, DatosBono, PlanillaDetalle, PlanillaFila, Recibo};
use super::presentacion::{armar_detalle, armar_recibo};
use super::repo;
use super::servicio::{TipoPlanilla, auditar, conflicto, exigir_borrador, recalcular_borrador, tipo_de};
use crate::error::ErrorApi;
use crate::estado::EstadoApp;
use crate::fechas::hoy_en_panama;
use crate::saldo::servicio::saldo_de;
use crate::usuarios::modelo::Usuario;
use crate::validacion::validar_texto;

/// Máximo de caracteres del concepto de un bono.
const MAXIMO_CONCEPTO: usize = 100;

/// Valida el concepto (1–100 caracteres) y el monto (mayor que cero, hasta 2 decimales y que quepa en la base).
fn validar_bono(concepto: &str, monto: Decimal) -> Result<(String, Decimal), ErrorApi> {
    let concepto = validar_texto(
        concepto,
        MAXIMO_CONCEPTO,
        "concepto_invalido",
        "El concepto debe tener entre 1 y 100 caracteres.",
    )?;
    let maximo = Decimal::new(999_999_999_999, 2);
    if monto <= Decimal::ZERO || monto.normalize().scale() > 2 || monto > maximo {
        return Err(ErrorApi::Validacion {
            codigo: "monto_invalido",
            mensaje: "El monto debe ser mayor que cero y tener como máximo 2 decimales.".into(),
        });
    }
    Ok((concepto, monto))
}

/// Lo que se audita de un bono.
fn bono_en_json(bono_id: u64, persona_id: u64, concepto: &str, monto: Decimal) -> Value {
    json!({"bono_id": bono_id, "persona_id": persona_id, "concepto": concepto, "monto": monto})
}

/// Bloquea la planilla y deja pasar solo un borrador de quincena (los bonos no existen en el XIII mes).
async fn bloquear_borrador_para_bonos(
    conexion: &mut sqlx::MySqlConnection,
    planilla_id: u64,
) -> Result<PlanillaFila, ErrorApi> {
    let planilla = repo::buscar_planilla_para_actualizar(conexion, planilla_id).await?.ok_or(ErrorApi::NoEncontrado)?;
    exigir_borrador(&planilla, "La planilla ya está cerrada: no se pueden cambiar los bonos.")?;
    match tipo_de(&planilla)? {
        TipoPlanilla::Quincena => Ok(planilla),
        TipoPlanilla::Decimo => Err(conflicto("no_admite_bonos", "El XIII mes no admite bonos.")),
    }
}

/// Recalcula el borrador (tras un cambio de bonos) y devuelve el recibo de la persona.
async fn recalcular_y_leer(
    conexion: &mut sqlx::MySqlConnection,
    planilla: &PlanillaFila,
    personas: &[super::modelo::PersonaPlanilla],
    persona_id: u64,
) -> Result<Recibo, ErrorApi> {
    recalcular_borrador(&mut *conexion, planilla, personas).await?;
    armar_recibo(conexion, planilla, persona_id).await
}

/// Agrega un bono a una persona del borrador y recalcula; devuelve su recibo.
pub async fn crear_bono(
    estado: &EstadoApp,
    actor: &Usuario,
    ip: Option<String>,
    planilla_id: u64,
    datos: DatosBono,
) -> Result<Recibo, ErrorApi> {
    let (concepto, monto) = validar_bono(&datos.concepto, datos.monto)?;
    let mut transaccion = estado.pool.begin().await?;
    let planilla = bloquear_borrador_para_bonos(&mut transaccion, planilla_id).await?;
    let personas = repo::personas_que_entran(&mut transaccion).await?;
    repo::recibo_de_persona(&mut transaccion, planilla_id, datos.persona_id).await?.ok_or(ErrorApi::NoEncontrado)?;
    let bono_id =
        repo::insertar_bono(&mut transaccion, planilla_id, datos.persona_id, &concepto, monto, actor.id).await?;
    let recibo = recalcular_y_leer(&mut transaccion, &planilla, &personas, datos.persona_id).await?;
    let nuevo = bono_en_json(bono_id, datos.persona_id, &concepto, monto);
    auditar(&mut transaccion, actor, ip, "bono_creado", planilla_id, (None, Some(nuevo))).await?;
    transaccion.commit().await?;
    Ok(recibo)
}

/// Lee el bono de la planilla ya bloqueada; 404 si no existe o es de otra planilla.
async fn bono_de_la_planilla(
    conexion: &mut sqlx::MySqlConnection,
    planilla_id: u64,
    bono_id: u64,
) -> Result<BonoFila, ErrorApi> {
    repo::buscar_bono(conexion, planilla_id, bono_id).await?.ok_or(ErrorApi::NoEncontrado)
}

/// Cambia el concepto y el monto de un bono del borrador y recalcula; devuelve el recibo de la persona.
pub async fn editar_bono(
    estado: &EstadoApp,
    actor: &Usuario,
    ip: Option<String>,
    planilla_id: u64,
    bono_id: u64,
    cambios: CambiosBono,
) -> Result<Recibo, ErrorApi> {
    let (concepto, monto) = validar_bono(&cambios.concepto, cambios.monto)?;
    let mut transaccion = estado.pool.begin().await?;
    let planilla = bloquear_borrador_para_bonos(&mut transaccion, planilla_id).await?;
    let personas = repo::personas_que_entran(&mut transaccion).await?;
    let anterior = bono_de_la_planilla(&mut transaccion, planilla_id, bono_id).await?;
    repo::actualizar_bono(&mut transaccion, bono_id, &concepto, monto).await?;
    let recibo = recalcular_y_leer(&mut transaccion, &planilla, &personas, anterior.persona_id).await?;
    let antes = bono_en_json(bono_id, anterior.persona_id, &anterior.concepto, anterior.monto);
    let despues = bono_en_json(bono_id, anterior.persona_id, &concepto, monto);
    auditar(&mut transaccion, actor, ip, "bono_editado", planilla_id, (Some(antes), Some(despues))).await?;
    transaccion.commit().await?;
    Ok(recibo)
}

/// Quita un bono del borrador (por el id ya leído) y recalcula; devuelve el recibo de la persona.
pub async fn quitar_bono(
    estado: &EstadoApp,
    actor: &Usuario,
    ip: Option<String>,
    planilla_id: u64,
    bono_id: u64,
) -> Result<Recibo, ErrorApi> {
    let mut transaccion = estado.pool.begin().await?;
    let planilla = bloquear_borrador_para_bonos(&mut transaccion, planilla_id).await?;
    let personas = repo::personas_que_entran(&mut transaccion).await?;
    let anterior = bono_de_la_planilla(&mut transaccion, planilla_id, bono_id).await?;
    repo::borrar_bono(&mut transaccion, anterior.id).await?;
    let recibo = recalcular_y_leer(&mut transaccion, &planilla, &personas, anterior.persona_id).await?;
    let antes = bono_en_json(bono_id, anterior.persona_id, &anterior.concepto, anterior.monto);
    auditar(&mut transaccion, actor, ip, "bono_quitado", planilla_id, (Some(antes), None)).await?;
    transaccion.commit().await?;
    Ok(recibo)
}

/// Cierra la planilla: la recalcula, verifica que no falte nada, copia los parámetros y el saldo de vacaciones de cada
/// recibo y ya no vuelve a cambiar. Todo en una transacción con la planilla bloqueada.
pub async fn cerrar(
    estado: &EstadoApp,
    actor: &Usuario,
    ip: Option<String>,
    planilla_id: u64,
) -> Result<PlanillaDetalle, ErrorApi> {
    let mut transaccion = estado.pool.begin().await?;
    let planilla =
        repo::buscar_planilla_para_actualizar(&mut transaccion, planilla_id).await?.ok_or(ErrorApi::NoEncontrado)?;
    exigir_borrador(&planilla, "La planilla ya está cerrada.")?;
    let detalle = match tipo_de(&planilla)? {
        TipoPlanilla::Quincena => cerrar_quincena(&mut transaccion, actor, ip, &planilla).await?,
        TipoPlanilla::Decimo => cerrar_decimo(&mut transaccion, actor, ip, &planilla).await?,
    };
    transaccion.commit().await?;
    Ok(detalle)
}

/// Cierre de una quincena (la planilla ya está bloqueada y en borrador).
async fn cerrar_quincena(
    conexion: &mut sqlx::MySqlConnection,
    actor: &Usuario,
    ip: Option<String>,
    planilla: &PlanillaFila,
) -> Result<PlanillaDetalle, ErrorApi> {
    if hoy_en_panama() < planilla.fin {
        return Err(conflicto("aun_no_se_puede_cerrar", "La quincena todavía no termina: no se puede cerrar."));
    }
    let personas = repo::personas_que_entran(&mut *conexion).await?;
    let (recibos, cfg) = recalcular_borrador(&mut *conexion, planilla, &personas).await?;
    sellar(conexion, actor, ip, planilla, recibos, &cfg).await
}

/// Cierre de una partida del XIII mes (la planilla ya está bloqueada y en borrador): solo desde su fecha de pago y con
/// todas las quincenas de la app que cubre ya cerradas.
async fn cerrar_decimo(
    conexion: &mut sqlx::MySqlConnection,
    actor: &Usuario,
    ip: Option<String>,
    planilla: &PlanillaFila,
) -> Result<PlanillaDetalle, ErrorApi> {
    if hoy_en_panama() < planilla.fin {
        return Err(conflicto("aun_no_se_puede_cerrar", "La partida todavía no termina: no se puede cerrar."));
    }
    let personas = repo::personas_que_entran(&mut *conexion).await?;
    let (recibos, cfg) = recalcular_decimo(&mut *conexion, planilla, &personas).await?;
    if !repo::quincenas_sin_cerrar_de(&mut *conexion, &partida_de(planilla)?.quincenas()).await?.is_empty() {
        return Err(conflicto(
            "quincenas_sin_cerrar",
            "Hay quincenas de la partida sin cerrar: ciérralas antes de cerrar el XIII mes.",
        ));
    }
    sellar(conexion, actor, ip, planilla, recibos, &cfg).await
}

/// Último paso común del cierre de cualquier tipo: verifica que no falte nada, copia el saldo de vacaciones de cada
/// recibo, marca la planilla cerrada con la copia de los parámetros, audita y devuelve el detalle.
async fn sellar(
    conexion: &mut sqlx::MySqlConnection,
    actor: &Usuario,
    ip: Option<String>,
    planilla: &PlanillaFila,
    recibos: usize,
    cfg: &ConfiguracionPlanilla,
) -> Result<PlanillaDetalle, ErrorApi> {
    verificar_que_no_falte_nada(&mut *conexion, planilla).await?;
    for recibo in repo::recibos_de_planilla(&mut *conexion, planilla.id).await? {
        let saldo = saldo_de(&mut *conexion, recibo.persona_id).await?;
        repo::guardar_saldo_vacaciones(&mut *conexion, recibo.id, saldo.disponibles).await?;
    }
    repo::marcar_cerrada(&mut *conexion, planilla.id, actor.id, cfg).await?;
    let nuevo = json!({"tipo": planilla.tipo, "inicio": planilla.inicio, "fin": planilla.fin, "recibos": recibos});
    auditar(&mut *conexion, actor, ip, "planilla_cerrada", planilla.id, (None, Some(nuevo))).await?;
    let cerrada = repo::buscar_planilla(&mut *conexion, planilla.id).await?.ok_or(ErrorApi::NoEncontrado)?;
    armar_detalle(conexion, &cerrada).await
}

/// 409 `faltan_datos` si alguien no tiene salario, departamento (u horario) o si un bono quedó sin recibo calculado.
async fn verificar_que_no_falte_nada(
    conexion: &mut sqlx::MySqlConnection,
    planilla: &PlanillaFila,
) -> Result<(), ErrorApi> {
    let detalle = armar_detalle(&mut *conexion, planilla).await?;
    let calculados: HashSet<u64> = repo::recibos_de_planilla(&mut *conexion, planilla.id)
        .await?
        .into_iter()
        .filter(|recibo| recibo.tipo_jornada.is_some())
        .map(|recibo| recibo.persona_id)
        .collect();
    let mut con_bonos: Vec<u64> =
        repo::bonos_de_planilla(&mut *conexion, planilla.id).await?.into_iter().map(|bono| bono.persona_id).collect();
    con_bonos.sort_unstable();
    con_bonos.dedup();
    con_bonos.retain(|persona| !calculados.contains(persona));
    let con_bonos_sin_recibo = repo::resumenes_de_personas(&mut *conexion, &con_bonos).await?;
    let (sin_salario, sin_departamento) = (detalle.avisos.sin_salario, detalle.avisos.sin_departamento);
    if sin_salario.is_empty() && sin_departamento.is_empty() && con_bonos_sin_recibo.is_empty() {
        return Ok(());
    }
    Err(ErrorApi::ConflictoConDetalle {
        codigo: "faltan_datos",
        mensaje:
            "Faltan datos para cerrar: revisa quién no tiene salario, departamento u horario, o tiene bonos sin recibo."
                .into(),
        detalle: json!({
            "sin_salario": sin_salario,
            "sin_departamento": sin_departamento,
            "con_bonos_sin_recibo": con_bonos_sin_recibo,
        }),
    })
}
