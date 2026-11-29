//! Patrón Capa de servicio: junta las listas de eventos (hoy solo solicitudes aprobadas), aplica el alcance y la
//! privacidad por rol y entrega cada evento con las fechas que ocupa ya calculadas. Solo lectura: no bloquea ni audita.

use chrono::NaiveDate;

use crate::calendario::modelo::{
    Calendario, ConsultaCalendario, DiaDelCalendario, EventoDelCalendario, FeriadoDelCalendario, SolicitudAprobada,
};
use crate::calendario::reglas::{alcance, fechas_visibles, ve_tipo_de_permiso, Alcance};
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
        tipo: fila.tipo,
        persona: PersonaResumen { id: fila.solicitante_id, nombre_completo: fila.solicitante_nombre },
        departamento: DepartamentoResumen { id: fila.departamento_id, nombre: fila.departamento_nombre },
        fechas,
        hora_inicio: fila.hora_inicio.map(hora_a_texto),
        hora_fin: fila.hora_fin.map(hora_a_texto),
        tipo_permiso,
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
