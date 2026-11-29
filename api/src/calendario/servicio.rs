//! Patrón Capa de servicio: junta las listas de eventos (solicitudes aprobadas, ausencias y tardanzas decididas, horas extra confirmadas), aplica el alcance y la
//! privacidad por rol y entrega cada evento con las fechas que ocupa ya calculadas. Solo lectura: no bloquea ni audita.

use chrono::NaiveDate;

use crate::calendario::modelo::{
    Calendario, ConsultaCalendario, DiaDelCalendario, EventoDelCalendario, FeriadoDelCalendario, HorasExtraConfirmadas,
    IncidenciaDecidida, SolicitudAprobada,
};
use crate::calendario::reglas::{
    alcance, fechas_visibles, inicio_de_tardanza, ve_registro, ve_tipo_de_permiso, Alcance, TipoEvento,
};
use crate::calendario::repo;
use crate::departamentos::modelo::Departamento;
use crate::departamentos::reglas::hora_a_texto;
use crate::departamentos::repo as repo_departamentos;
use crate::error::ErrorApi;
use crate::estado::EstadoApp;
use crate::feriados::repo as repo_feriados;
use crate::solicitudes::modelo::{DepartamentoResumen, PersonaResumen, TipoPermisoResumen};
use crate::solicitudes::reglas::TipoSolicitud;
use crate::solicitudes::servicio::dias_disponibles;
use crate::usuarios::modelo::Usuario;

/// Máximo de días que puede cubrir una consulta del calendario (un mes con sus semanas incompletas).
const MAXIMO_DIAS_DE_RANGO: i64 = 62;

/// Calendario de quién está fuera entre `desde` y `hasta`, con el alcance y la privacidad que le toca a `actor`.
pub async fn calendario(estado: &EstadoApp, actor: &Usuario, consulta: ConsultaCalendario) -> Result<Calendario, ErrorApi> {
    let ConsultaCalendario { desde, hasta, departamento_id } = consulta;
    if hasta < desde || (hasta - desde).num_days() + 1 > MAXIMO_DIAS_DE_RANGO {
        return Err(ErrorApi::Validacion {
            codigo: "rango_invalido",
            mensaje: "El rango debe ir de una fecha inicial a una final posterior, de máximo 62 días.".into(),
        });
    }
    let alcance = alcance(actor.rol, actor.departamento_id, departamento_id)?;
    let mut conexion = estado.pool.acquire().await?;
    let departamento = match alcance {
        Alcance::Departamento(id) => Some(repo_departamentos::buscar_por_id(&mut *conexion, id).await?.ok_or(ErrorApi::NoEncontrado)?),
        Alcance::Empresa => None,
    };

    let feriados = repo_feriados::feriados_con_nombre_entre(&mut *conexion, desde, hasta)
        .await?
        .into_iter()
        .map(|(fecha, nombre)| FeriadoDelCalendario { fecha, nombre })
        .collect();
    let dias = match &departamento {
        Some(departamento) => dias_del_departamento(&mut conexion, departamento, desde, hasta).await?,
        None => Vec::new(),
    };
    let aprobadas = repo::aprobadas_entre(&mut conexion, &alcance, actor.id, desde, hasta).await?;
    let ids_de_permisos: Vec<u64> =
        aprobadas.iter().filter(|fila| fila.tipo != TipoSolicitud::Vacaciones).map(|fila| fila.id).collect();
    let dias_de_cupo = repo::dias_de_cupo_de(&mut conexion, &ids_de_permisos, desde, hasta).await?;

    let mut eventos: Vec<EventoDelCalendario> = aprobadas
        .into_iter()
        .filter_map(|fila| {
            let cupo = dias_de_cupo.get(&fila.id).map(Vec::as_slice).unwrap_or_default();
            armar_evento(actor, fila, cupo, desde, hasta)
        })
        .collect();
    eventos.extend(eventos_de_incidencias(&mut conexion, actor, &alcance, desde, hasta).await?);
    eventos.extend(eventos_de_horas_extra(&mut conexion, actor, &alcance, desde, hasta).await?);
    ordenar_eventos(&mut eventos);
    let departamento = departamento.map(|departamento| DepartamentoResumen { id: departamento.id, nombre: departamento.nombre });
    Ok(Calendario { departamento, feriados, dias, eventos })
}

/// Estado de cada día del departamento (laborable y lleno), con la misma regla que la disponibilidad al pedir.
async fn dias_del_departamento(
    conexion: &mut sqlx::MySqlConnection,
    departamento: &Departamento,
    desde: NaiveDate,
    hasta: NaiveDate,
) -> Result<Vec<DiaDelCalendario>, ErrorApi> {
    let dias = dias_disponibles(conexion, departamento, desde, hasta).await?;
    Ok(dias.into_iter().map(|dia| DiaDelCalendario { fecha: dia.fecha, laborable: dia.laborable, lleno: dia.lleno }).collect())
}

/// Convierte una solicitud aprobada en evento para `actor`; `None` si no ocupa ninguna fecha de la ventana.
fn armar_evento(
    actor: &Usuario,
    fila: SolicitudAprobada,
    dias_de_cupo: &[NaiveDate],
    desde: NaiveDate,
    hasta: NaiveDate,
) -> Option<EventoDelCalendario> {
    let fechas = fechas_visibles(fila.tipo, fila.fecha_inicio, fila.fecha_fin, dias_de_cupo, desde, hasta);
    if fechas.is_empty() {
        return None;
    }
    let es_mio = fila.solicitante_id == actor.id;
    let es_su_supervisor = fila.supervisor_id == Some(actor.id);
    let tipo_permiso = match (fila.tipo_permiso_id, fila.tipo_permiso_nombre) {
        (Some(id), Some(nombre)) if ve_tipo_de_permiso(actor.rol, es_mio, es_su_supervisor) => {
            Some(TipoPermisoResumen { id, nombre })
        }
        _ => None,
    };
    Some(EventoDelCalendario {
        tipo: TipoEvento::from(fila.tipo),
        persona: PersonaResumen { id: fila.solicitante_id, nombre_completo: fila.solicitante_nombre },
        departamento: DepartamentoResumen { id: fila.departamento_id, nombre: fila.departamento_nombre },
        fechas,
        hora_inicio: fila.hora_inicio.map(hora_a_texto),
        hora_fin: fila.hora_fin.map(hora_a_texto),
        tipo_permiso,
        motivo: None,
        es_mio,
    })
}

/// Ordena por primera fecha, hora de inicio (los de día completo primero) y nombre.
fn ordenar_eventos(eventos: &mut [EventoDelCalendario]) {
    eventos.sort_by(|a, b| {
        a.fechas[0]
            .cmp(&b.fechas[0])
            .then_with(|| a.hora_inicio.cmp(&b.hora_inicio))
            .then_with(|| a.persona.nombre_completo.cmp(&b.persona.nombre_completo))
    });
}

/// Ausencias y tardanzas decididas como eventos para `actor`, con una consulta para los registros y otra para los días.
async fn eventos_de_incidencias(
    conexion: &mut sqlx::MySqlConnection,
    actor: &Usuario,
    alcance: &Alcance,
    desde: NaiveDate,
    hasta: NaiveDate,
) -> Result<Vec<EventoDelCalendario>, ErrorApi> {
    let filas = repo::incidencias_decididas_entre(conexion, alcance, actor.id, desde, hasta).await?;
    let ids_de_ausencias: Vec<u64> = filas.iter().filter(|fila| fila.tipo == "ausencia").map(|fila| fila.id).collect();
    let dias = repo::dias_de_ausencias(conexion, &ids_de_ausencias, desde, hasta).await?;
    Ok(filas
        .into_iter()
        .filter_map(|fila| {
            let dias_de_la_ausencia = dias.get(&fila.id).cloned().unwrap_or_default();
            armar_evento_de_incidencia(actor, fila, dias_de_la_ausencia)
        })
        .collect())
}

/// Convierte una ausencia o tardanza en evento; `None` si `actor` no puede verla o no cae en la ventana.
fn armar_evento_de_incidencia(actor: &Usuario, fila: IncidenciaDecidida, dias_de_la_ausencia: Vec<NaiveDate>) -> Option<EventoDelCalendario> {
    let es_mio = fila.persona_id == actor.id;
    let es_su_supervisor = fila.supervisor_id == Some(actor.id);
    let (tipo, fechas, hora_inicio, hora_fin) = match (fila.tipo.as_str(), fila.hora_llegada, fila.minutos) {
        ("tardanza", Some(llegada), Some(minutos)) => {
            // La tardanza es de un solo día: su fecha ya cae en la ventana porque el repositorio filtró por ella.
            let inicio = inicio_de_tardanza(llegada, u32::from(minutos));
            (TipoEvento::Tardanza, vec![fila.fecha_inicio], Some(hora_a_texto(inicio)), Some(hora_a_texto(llegada)))
        }
        ("ausencia", _, _) => (TipoEvento::Ausencia, dias_de_la_ausencia, None, None),
        _ => return None,
    };
    if fechas.is_empty() || !ve_registro(tipo, actor.rol, es_mio, es_su_supervisor) {
        return None;
    }
    let motivo = if ve_tipo_de_permiso(actor.rol, es_mio, es_su_supervisor) { fila.motivo } else { None };
    Some(EventoDelCalendario {
        tipo,
        persona: PersonaResumen { id: fila.persona_id, nombre_completo: fila.persona_nombre },
        departamento: DepartamentoResumen { id: fila.departamento_id, nombre: fila.departamento_nombre },
        fechas,
        hora_inicio,
        hora_fin,
        tipo_permiso: None,
        motivo,
        es_mio,
    })
}

/// Horas extra confirmadas como eventos para `actor`, con una consulta para los registros y otra para las fechas de sus tramos.
async fn eventos_de_horas_extra(
    conexion: &mut sqlx::MySqlConnection,
    actor: &Usuario,
    alcance: &Alcance,
    desde: NaiveDate,
    hasta: NaiveDate,
) -> Result<Vec<EventoDelCalendario>, ErrorApi> {
    let filas = repo::horas_extra_confirmadas_entre(conexion, alcance, actor.id, desde, hasta).await?;
    let ids: Vec<u64> = filas.iter().map(|fila| fila.id).collect();
    let fechas = repo::fechas_de_tramos(conexion, &ids, desde, hasta).await?;
    Ok(filas
        .into_iter()
        .filter_map(|fila| {
            let fechas_del_registro = fechas.get(&fila.id).cloned().unwrap_or_default();
            armar_evento_de_horas_extra(actor, fila, fechas_del_registro)
        })
        .collect())
}

/// Convierte unas horas extra en evento (horas del registro completo); `None` si `actor` no puede verlas.
fn armar_evento_de_horas_extra(actor: &Usuario, fila: HorasExtraConfirmadas, fechas: Vec<NaiveDate>) -> Option<EventoDelCalendario> {
    let es_mio = fila.persona_id == actor.id;
    let es_su_supervisor = fila.supervisor_id == Some(actor.id);
    if fechas.is_empty() || !ve_registro(TipoEvento::HorasExtra, actor.rol, es_mio, es_su_supervisor) {
        return None;
    }
    Some(EventoDelCalendario {
        tipo: TipoEvento::HorasExtra,
        persona: PersonaResumen { id: fila.persona_id, nombre_completo: fila.persona_nombre },
        departamento: DepartamentoResumen { id: fila.departamento_id, nombre: fila.departamento_nombre },
        fechas,
        hora_inicio: Some(hora_a_texto(fila.inicio.time())),
        hora_fin: Some(hora_a_texto(fila.fin.time())),
        tipo_permiso: None,
        motivo: None,
        es_mio,
    })
}
