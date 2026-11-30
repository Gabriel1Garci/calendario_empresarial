//! Patrón Servicio de dominio (aprobación en dos niveles): el supervisor aprueba su nivel, RRHH confirma (y congela
//! los tramos) y cualquiera de los dos rechaza con motivo. Orden de bloqueo en todas las decisiones: quien decide
//! (compartido) y la persona (`FOR UPDATE`) por id ascendente, luego el departamento, luego el registro, y el estado
//! se relee ya con bloqueo. Lo decide el departamento del REGISTRO (su supervisor asignado), no el rol ni el
//! departamento actual de la persona.

use serde_json::json;

use crate::departamentos::modelo::Departamento;
use crate::departamentos::repo as repo_departamentos;
use crate::error::ErrorApi;
use crate::estado::EstadoApp;
use crate::horas_extra::bitacora::auditar;
use crate::horas_extra::desglose::{cargar_contexto, DatosDelRegistro};
use crate::horas_extra::modelo::{HorasExtra, HorasExtraBloqueada, Rechazo};
use crate::horas_extra::presentacion::armar_publica;
use crate::horas_extra::repo;
use crate::horas_extra::reglas::{siguiente_estado, AccionHorasExtra};
use crate::horas_extra::servicio::departamento_sin_supervisor;
use crate::incidencias::servicio::bloquear_persona_y_actor;
use crate::roles::Rol;
use crate::usuarios::modelo::Usuario;
use crate::validacion::validar_texto;

/// Máximo de caracteres del motivo de rechazo.
const MAXIMO_MOTIVO: usize = 300;

/// Lo que queda bloqueado al decidir: el registro, su departamento y la persona.
struct Bloqueado {
    registro: HorasExtraBloqueada,
    departamento: Departamento,
    persona: Usuario,
}

/// Persona y departamento del registro, leídos por el pool ANTES de abrir la transacción para saber qué bloquear.
async fn ubicar(estado: &EstadoApp, id: u64) -> Result<(u64, u64), ErrorApi> {
    repo::persona_y_departamento_de(&estado.pool, id).await?.ok_or(ErrorApi::NoEncontrado)
}

/// Bloquea quien decide y la persona (por id), el departamento y el registro, en ese orden, y relee el registro.
/// Si el registro cambió de persona o de departamento mientras tanto, 409 `transicion_invalida`.
async fn bloquear(
    conexion: &mut sqlx::MySqlConnection,
    actor_id: u64,
    id: u64,
    (persona_id, departamento_id): (u64, u64),
) -> Result<Bloqueado, ErrorApi> {
    let persona = bloquear_persona_y_actor(&mut *conexion, actor_id, persona_id)
        .await?
        .ok_or_else(|| ErrorApi::Interno(anyhow::anyhow!("la persona {persona_id} del registro no existe")))?;
    let departamento = repo_departamentos::buscar_por_id_para_actualizar(&mut *conexion, departamento_id)
        .await?
        .ok_or_else(|| ErrorApi::Interno(anyhow::anyhow!("el departamento {departamento_id} del registro no existe")))?;
    let registro = repo::bloquear_para_decidir(&mut *conexion, id).await?.ok_or(ErrorApi::NoEncontrado)?;
    if registro.persona_id != persona_id || registro.departamento_id != departamento_id {
        return Err(ErrorApi::Conflicto {
            codigo: "transicion_invalida",
            mensaje: "El registro cambió mientras se procesaba. Vuelve a intentarlo.".into(),
        });
    }
    Ok(Bloqueado { registro, departamento, persona })
}

/// Nadie decide lo suyo: 409 `registro_propio`.
fn exigir_que_no_sea_propio(actor: &Usuario, registro: &HorasExtraBloqueada) -> Result<(), ErrorApi> {
    if registro.persona_id == actor.id {
        return Err(ErrorApi::Conflicto {
            codigo: "registro_propio",
            mensaje: "No puedes decidir horas extra tuyas; debe hacerlo otra persona.".into(),
        });
    }
    Ok(())
}

/// Entrega el registro ya actualizado, tal como lo ve el cliente.
async fn publica_actualizada(conexion: &mut sqlx::MySqlConnection, id: u64) -> Result<HorasExtra, ErrorApi> {
    let fila = repo::buscar_por_id(&mut *conexion, id).await?.ok_or(ErrorApi::NoEncontrado)?;
    armar_publica(conexion, fila).await
}

/// El supervisor del departamento del registro aprueba su nivel: pasa a `pendiente_rrhh`. Quien no lo es, 404.
pub async fn aprobar_supervisor(
    estado: &EstadoApp,
    actor: &Usuario,
    ip: Option<String>,
    id: u64,
) -> Result<HorasExtra, ErrorApi> {
    let ubicacion = ubicar(estado, id).await?;
    let mut transaccion = estado.pool.begin().await?;
    let bloqueado = bloquear(&mut transaccion, actor.id, id, ubicacion).await?;
    if bloqueado.departamento.supervisor_id != Some(actor.id) {
        return Err(ErrorApi::NoEncontrado);
    }
    exigir_que_no_sea_propio(actor, &bloqueado.registro)?;
    let nuevo_estado = siguiente_estado(bloqueado.registro.estado, AccionHorasExtra::AprobarSupervisor)?;
    repo::guardar_decision(&mut transaccion, id, nuevo_estado, Some(actor.id), None, None).await?;
    let anterior = Some(json!({"estado": bloqueado.registro.estado.codigo()}));
    let nuevo = json!({"estado": nuevo_estado.codigo(), "decidida_por": actor.id});
    auditar(&mut transaccion, actor.id, ip, "horas_extra_aprobadas_supervisor", id, anterior, nuevo).await?;
    let publica = publica_actualizada(&mut transaccion, id).await?;
    transaccion.commit().await?;
    Ok(publica)
}

/// RRHH confirma: recalcula el desglose dentro de la transacción (con las horas ya confirmadas de la persona, que
/// quedó bloqueada) y congela los tramos. También confirma lo `pendiente_supervisor` que ningún supervisor puede decidir.
pub async fn confirmar(
    estado: &EstadoApp,
    actor: &Usuario,
    ip: Option<String>,
    id: u64,
) -> Result<HorasExtra, ErrorApi> {
    let ubicacion = ubicar(estado, id).await?;
    let mut transaccion = estado.pool.begin().await?;
    let Bloqueado { registro, departamento, persona } = bloquear(&mut transaccion, actor.id, id, ubicacion).await?;
    exigir_que_no_sea_propio(actor, &registro)?;
    let accion =
        AccionHorasExtra::Confirmar { departamento_sin_supervisor: departamento_sin_supervisor(&departamento, persona.id) };
    let nuevo_estado = siguiente_estado(registro.estado, accion)?;

    let datos = DatosDelRegistro {
        persona_id: persona.id,
        departamento_id: registro.departamento_id,
        inicio: registro.inicio,
        fin: registro.fin,
        salario: persona.salario_mensual,
        por_calcular: true,
    };
    let contexto = cargar_contexto(&mut transaccion, std::slice::from_ref(&datos)).await?;
    contexto.comprobar_fuera_de_horario(&datos)?;
    let tramos = contexto.calcular(&datos)?.ok_or_else(|| ErrorApi::Validacion {
        codigo: "sin_horario",
        mensaje: "El departamento no tenía un horario definido en esa fecha.".into(),
    })?;
    repo::insertar_tramos(&mut transaccion, id, &tramos).await?;
    repo::guardar_decision(&mut transaccion, id, nuevo_estado, None, Some(actor.id), None).await?;
    let total_horas = tramos.iter().map(|tramo| tramo.horas).sum::<rust_decimal::Decimal>().normalize();
    let anterior = Some(json!({"estado": registro.estado.codigo()}));
    let nuevo = json!({
        "estado": nuevo_estado.codigo(),
        "decidida_por": actor.id,
        "total_horas": total_horas,
        "tramos": tramos.len(),
    });
    auditar(&mut transaccion, actor.id, ip, "horas_extra_confirmadas", id, anterior, nuevo).await?;
    let publica = publica_actualizada(&mut transaccion, id).await?;
    transaccion.commit().await?;
    Ok(publica)
}

/// Rechaza con motivo obligatorio: el supervisor del departamento del registro (en `pendiente_supervisor`) o RRHH.
pub async fn rechazar(
    estado: &EstadoApp,
    actor: &Usuario,
    ip: Option<String>,
    id: u64,
    rechazo: Rechazo,
) -> Result<HorasExtra, ErrorApi> {
    let motivo = validar_texto(
        rechazo.motivo.as_deref().unwrap_or(""),
        MAXIMO_MOTIVO,
        "motivo_obligatorio",
        "Escribe el motivo del rechazo (máximo 300 caracteres).",
    )?;
    let ubicacion = ubicar(estado, id).await?;
    let mut transaccion = estado.pool.begin().await?;
    let Bloqueado { registro, departamento, persona } = bloquear(&mut transaccion, actor.id, id, ubicacion).await?;
    let por_rrhh = actor.rol == Rol::Rrhh;
    if !por_rrhh && departamento.supervisor_id != Some(actor.id) {
        return Err(ErrorApi::NoEncontrado);
    }
    exigir_que_no_sea_propio(actor, &registro)?;
    let accion = AccionHorasExtra::Rechazar {
        por_rrhh,
        departamento_sin_supervisor: departamento_sin_supervisor(&departamento, persona.id),
    };
    let nuevo_estado = siguiente_estado(registro.estado, accion)?;
    let (supervisor_id, rrhh_id) = ((!por_rrhh).then_some(actor.id), por_rrhh.then_some(actor.id));
    repo::guardar_decision(&mut transaccion, id, nuevo_estado, supervisor_id, rrhh_id, Some(&motivo)).await?;
    let anterior = Some(json!({"estado": registro.estado.codigo()}));
    let nuevo = json!({"estado": nuevo_estado.codigo(), "decidida_por": actor.id, "motivo": motivo});
    auditar(&mut transaccion, actor.id, ip, "horas_extra_rechazadas", id, anterior, nuevo).await?;
    let publica = publica_actualizada(&mut transaccion, id).await?;
    transaccion.commit().await?;
    Ok(publica)
}
