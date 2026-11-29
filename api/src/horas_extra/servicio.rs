//! Patrón Capa de servicio: aquí viven las reglas de registrar horas extra y de listar las bandejas (validaciones,
//! bloqueo de la persona, transacción y auditoría). Las decisiones (aprobar, confirmar, rechazar) están en
//! `aprobaciones`. Orden de bloqueo: usuario (id ascendente), departamento, registro.
//! Al registrar se bloquea la fila de la persona `FOR UPDATE` como PRIMERA lectura de la transacción: así dos
//! registros superpuestos a la vez no entran y la foto de la transacción se toma con el bloqueo ya concedido.

use chrono::{Duration, NaiveDateTime};
use serde_json::json;

use crate::departamentos::modelo::Departamento;
use crate::departamentos::repo as repo_departamentos;
use crate::error::ErrorApi;
use crate::estado::EstadoApp;
use crate::fechas::ahora_en_panama;
use crate::feriados::repo as repo_feriados;
use crate::horas_extra::bitacora::auditar;
use crate::horas_extra::calculo::{validar_bloques, validar_fuera_de_horario, CalendarioDepartamento};
use crate::horas_extra::modelo::{DatosHorasExtra, HorasExtra, NuevasHorasExtra};
use crate::horas_extra::presentacion::{armar_publica, armar_publicas};
use crate::horas_extra::repo;
use crate::horas_extra::reglas::{estado_inicial, se_solapan, validar_plazo};
use crate::solicitudes::reglas::horario_en;
use crate::solicitudes::servicio::a_vigencias;
use crate::usuarios;
use crate::usuarios::modelo::Usuario;
use crate::validacion::validar_texto;

/// Máximo de caracteres del comentario.
const MAXIMO_TEXTO: usize = 300;

/// Error 400 con el código y el mensaje dados.
fn invalido(codigo: &'static str, mensaje: &str) -> ErrorApi {
    ErrorApi::Validacion { codigo, mensaje: mensaje.into() }
}

/// Si el primer nivel lo decide RRHH en vez del supervisor: el departamento no tiene supervisor, o el supervisor es
/// la propia persona (no puede decidir sobre lo suyo y el registro quedaría sin quien lo resuelva).
pub fn departamento_sin_supervisor(departamento: &Departamento, persona_id: u64) -> bool {
    departamento.supervisor_id.is_none() || departamento.supervisor_id == Some(persona_id)
}

/// Lee un momento local "AAAA-MM-DDTHH:MM" (con o sin segundos); si no tiene ese formato, 400 `momento_invalido`.
fn leer_momento(texto: &str) -> Result<NaiveDateTime, ErrorApi> {
    ["%Y-%m-%dT%H:%M:%S", "%Y-%m-%dT%H:%M"]
        .iter()
        .find_map(|formato| NaiveDateTime::parse_from_str(texto.trim(), formato).ok())
        .ok_or_else(|| invalido("momento_invalido", "Indica la fecha y la hora con el formato AAAA-MM-DDTHH:MM."))
}

/// Registra horas extra de quien las pide (colaborador o supervisor). Nace `pendiente_supervisor`, o
/// `pendiente_rrhh` si es supervisor o nadie más puede decidir el primer nivel.
pub async fn registrar(
    estado: &EstadoApp,
    actor: &Usuario,
    ip: Option<String>,
    nueva: NuevasHorasExtra,
) -> Result<HorasExtra, ErrorApi> {
    let inicio = leer_momento(&nueva.inicio)?;
    let fin = leer_momento(&nueva.fin)?;
    let comentario = nueva
        .comentario
        .as_deref()
        .map(str::trim)
        .filter(|texto| !texto.is_empty())
        .map(|texto| validar_texto(texto, MAXIMO_TEXTO, "comentario_invalido", "El comentario no puede pasar de 300 caracteres."))
        .transpose()?;
    validar_bloques(inicio, fin)?;

    let mut transaccion = estado.pool.begin().await?;
    let persona = usuarios::repo::buscar_por_id_para_actualizar(&mut transaccion, actor.id)
        .await?
        .filter(|persona| persona.activo)
        .ok_or(ErrorApi::NoEncontrado)?;
    let departamento_id = persona
        .departamento_id
        .ok_or_else(|| invalido("sin_departamento", "Primero RRHH debe asignarte a un departamento."))?;
    validar_plazo(inicio, fin, ahora_en_panama(), persona.fecha_ingreso)?;
    let departamento = repo::bloquear_departamento_para_lectura(&mut transaccion, departamento_id)
        .await?
        .ok_or_else(|| ErrorApi::Interno(anyhow::anyhow!("el departamento {departamento_id} de la persona no existe")))?;

    let horarios = a_vigencias(&repo_departamentos::horarios_del_departamento(&mut *transaccion, departamento_id).await?);
    let horario = horario_en(&horarios, inicio.date())
        .ok_or_else(|| invalido("sin_horario", "El departamento no tenía un horario definido en esa fecha."))?;
    let cercanos =
        repo::intervalos_activos_entre(&mut transaccion, persona.id, inicio - Duration::days(1), fin + Duration::days(1)).await?;
    if cercanos.into_iter().any(|existente| se_solapan(existente, (inicio, fin))) {
        return Err(ErrorApi::Conflicto {
            codigo: "horas_extra_superpuestas",
            mensaje: "Ya tienes horas extra registradas que se solapan con ese horario.".into(),
        });
    }
    let feriados =
        repo_feriados::feriados_activos_entre(&mut *transaccion, inicio.date() - Duration::days(1), fin.date()).await?;
    let calendario = CalendarioDepartamento { dias_laborables: horario.dias_laborables.clone(), feriados };
    validar_fuera_de_horario(inicio, fin, horario.entrada, horario.salida, &calendario)?;

    let estado_nuevo = estado_inicial(persona.rol, departamento_sin_supervisor(&departamento, persona.id));
    let datos = DatosHorasExtra { persona_id: persona.id, departamento_id, inicio, fin, comentario, estado: estado_nuevo };
    let id = repo::insertar(&mut transaccion, &datos).await?;
    let nuevo = json!({
        "persona_id": datos.persona_id,
        "departamento_id": datos.departamento_id,
        "inicio": datos.inicio,
        "fin": datos.fin,
        "comentario": datos.comentario,
        "estado": estado_nuevo.codigo(),
    });
    auditar(&mut transaccion, actor.id, ip, "horas_extra_registradas", id, None, nuevo).await?;
    let fila = repo::buscar_por_id(&mut transaccion, id).await?.ok_or(ErrorApi::NoEncontrado)?;
    let publica = armar_publica(&mut transaccion, fila).await?;
    transaccion.commit().await?;
    Ok(publica)
}

/// Registros de la persona, los más recientes primero (máximo 200).
pub async fn mias(estado: &EstadoApp, actor: &Usuario) -> Result<Vec<HorasExtra>, ErrorApi> {
    let mut conexion = estado.pool.acquire().await?;
    let filas = repo::listar_de_persona(&mut conexion, actor.id).await?;
    armar_publicas(&mut conexion, filas).await
}

/// Bandeja del supervisor: los `pendiente_supervisor` de los departamentos que lidera, sin los suyos.
pub async fn bandeja_supervisor(estado: &EstadoApp, actor: &Usuario) -> Result<Vec<HorasExtra>, ErrorApi> {
    let mut conexion = estado.pool.acquire().await?;
    let filas = repo::pendientes_del_supervisor(&mut conexion, actor.id).await?;
    armar_publicas(&mut conexion, filas).await
}

/// Bandeja de RRHH: los `pendiente_rrhh` y los `pendiente_supervisor` que ningún supervisor puede decidir.
pub async fn bandeja_rrhh(estado: &EstadoApp) -> Result<Vec<HorasExtra>, ErrorApi> {
    let mut conexion = estado.pool.acquire().await?;
    let filas = repo::pendientes_de_rrhh(&mut conexion).await?;
    armar_publicas(&mut conexion, filas).await
}
