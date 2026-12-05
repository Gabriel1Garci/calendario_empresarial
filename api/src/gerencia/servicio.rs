//! Patrón Capa de servicio: arma el panel de Gerencia juntando una consulta por sección. Solo lectura: no bloquea ni
//! audita. Reutiliza el calendario (quién está fuera hoy) y el cálculo de saldo en vez de repetir sus reglas.

use std::collections::HashMap;

use chrono::{NaiveDateTime, Utc};
use rust_decimal::Decimal;
use sqlx::MySqlConnection;

use crate::calendario::modelo::ConsultaCalendario;
use crate::calendario::reglas::TipoEvento;
use crate::calendario::servicio::calendario;
use crate::departamentos::repo as repo_departamentos;
use crate::error::ErrorApi;
use crate::estado::EstadoApp;
use crate::fechas::hoy_en_panama;
use crate::gerencia::modelo::{
    ConsultaPanel, FilaPendiente, FilaPersonaConSaldo, FilaRanking, FueraHoyDeDepartamento, HorasExtraDeDepartamento,
    LineaDeRanking, PanelGerencia, Pendientes, Periodo, SaldoDePersona, SaldosVigilados, SolicitudAntigua,
};
use crate::gerencia::reglas::{
    a_texto, dias_esperando, horas_de_franjas, mas_de_dos_dias, ordenar_ranking, rango_del_mes, validar_periodo,
};
use crate::gerencia::repo;
use crate::saldo::repo as repo_saldo;
use crate::saldo::servicio::saldo_calculado;
use crate::solicitudes::modelo::{DepartamentoResumen, PersonaResumen};
use crate::usuarios::modelo::Usuario;

/// Saldo a partir del cual Gerencia quiere enterarse de que alguien acumula demasiadas vacaciones.
const SALDO_ALTO: i64 = 30;

/// Nombre con que se agrupan las horas extra de recibos sin departamento.
const SIN_DEPARTAMENTO: &str = "Sin departamento";

/// Arma el panel de Gerencia para `actor` (Gerencia o RRHH): errores de período y departamento primero, luego las secciones.
pub async fn panel(estado: &EstadoApp, actor: &Usuario, consulta: ConsultaPanel) -> Result<PanelGerencia, ErrorApi> {
    let hoy = hoy_en_panama();
    let (anio, mes) = validar_periodo(consulta.anio, consulta.mes, hoy)?;
    let (desde, hasta) = rango_del_mes(anio, mes);
    let departamento_id = consulta.departamento_id;

    // Primero la lista de departamentos y su validación; la conexión se suelta antes de llamar al calendario,
    // que toma la suya (así un panel nunca retiene dos conexiones del pool a la vez).
    let departamentos = {
        let mut conexion = estado.pool.acquire().await?;
        repo_departamentos::listar(&mut *conexion).await?
    };
    let filtro = match departamento_id {
        Some(id) => Some(departamentos.iter().find(|departamento| departamento.id == id).ok_or_else(departamento_no_existe)?),
        None => None,
    };
    let nombre_del_filtro = filtro.map(|departamento| departamento.nombre.as_str());

    let fuera_hoy = fuera_hoy(estado, actor, hoy, departamento_id).await?;
    let mut conexion = estado.pool.acquire().await?;
    let ranking = ranking(&mut conexion, desde, hasta, departamento_id).await?;
    let horas_extra = horas_extra(&mut conexion, desde, hasta, nombre_del_filtro).await?;
    let saldos = saldos(&mut conexion, departamento_id).await?;
    let pendientes = pendientes(&mut conexion, departamento_id).await?;

    Ok(PanelGerencia {
        periodo: Periodo { anio, mes, desde, hasta },
        hoy,
        departamentos: departamentos.into_iter().map(|d| DepartamentoResumen { id: d.id, nombre: d.nombre }).collect(),
        fuera_hoy,
        ranking,
        horas_extra,
        saldos,
        pendientes,
    })
}

/// Error 404 de un departamento que no existe.
fn departamento_no_existe() -> ErrorApi {
    ErrorApi::NoEncontradoCon { codigo: "departamento_no_existe", mensaje: "El departamento no existe.".into() }
}

/// Resumen del departamento de una fila, si la persona tiene uno.
fn resumen_de(id: Option<u64>, nombre: Option<String>) -> Option<DepartamentoResumen> {
    match (id, nombre) {
        (Some(id), Some(nombre)) => Some(DepartamentoResumen { id, nombre }),
        _ => None,
    }
}

/// Quién está fuera hoy por departamento: los eventos del calendario de hoy (vacaciones, permisos y ausencias),
/// una vez por persona en cada lista. Solo departamentos con alguien fuera, por nombre.
async fn fuera_hoy(
    estado: &EstadoApp,
    actor: &Usuario,
    hoy: chrono::NaiveDate,
    departamento_id: Option<u64>,
) -> Result<Vec<FueraHoyDeDepartamento>, ErrorApi> {
    let del_dia = calendario(estado, actor, ConsultaCalendario { desde: hoy, hasta: hoy, departamento_id }).await?;
    let mut por_departamento: HashMap<u64, FueraHoyDeDepartamento> = HashMap::new();
    // El calendario siempre agrega los eventos propios de quien consulta (RRHH puede estar fuera hoy): con filtro se
    // descartan los de otros departamentos.
    let eventos = del_dia.eventos.into_iter().filter(|evento| departamento_id.is_none_or(|id| evento.departamento.id == id));
    for evento in eventos {
        let grupo = por_departamento.entry(evento.departamento.id).or_insert_with(|| FueraHoyDeDepartamento {
            departamento: evento.departamento.clone(),
            vacaciones: Vec::new(),
            permisos: Vec::new(),
            ausencias: Vec::new(),
        });
        let lista = match evento.tipo {
            TipoEvento::Vacaciones => &mut grupo.vacaciones,
            TipoEvento::PermisoDia | TipoEvento::PermisoHoras => &mut grupo.permisos,
            TipoEvento::Ausencia => &mut grupo.ausencias,
            TipoEvento::Tardanza | TipoEvento::HorasExtra => continue,
        };
        if !lista.iter().any(|persona| persona.id == evento.persona.id) {
            lista.push(evento.persona);
        }
    }
    let mut grupos: Vec<FueraHoyDeDepartamento> = por_departamento.into_values().collect();
    for grupo in &mut grupos {
        for lista in [&mut grupo.vacaciones, &mut grupo.permisos, &mut grupo.ausencias] {
            lista.sort_by(|a, b| a.nombre_completo.cmp(&b.nombre_completo));
        }
    }
    grupos.sort_by(|a, b| a.departamento.nombre.cmp(&b.departamento.nombre));
    Ok(grupos)
}

/// Ranking por persona del período, ya ordenado y con los permisos convertidos a días y horas.
async fn ranking(
    conexion: &mut MySqlConnection,
    desde: chrono::NaiveDate,
    hasta: chrono::NaiveDate,
    departamento_id: Option<u64>,
) -> Result<Vec<LineaDeRanking>, ErrorApi> {
    let mut filas: Vec<FilaRanking> = repo::ranking_del_periodo(conexion, desde, hasta, departamento_id).await?;
    ordenar_ranking(&mut filas);
    Ok(filas
        .into_iter()
        .map(|fila| LineaDeRanking {
            persona: PersonaResumen { id: fila.persona_id, nombre_completo: fila.nombre_completo },
            departamento: resumen_de(fila.departamento_id, fila.departamento_nombre),
            ausencias_justificadas: fila.ausencias_justificadas,
            ausencias_injustificadas: fila.ausencias_injustificadas,
            tardanzas: fila.tardanzas,
            minutos_tardanza: fila.minutos_tardanza,
            dias_permiso: a_texto(Decimal::from(fila.dias_permiso)),
            horas_permiso: a_texto(horas_de_franjas(fila.franjas_permiso)),
        })
        .collect())
}

/// Horas extra pagadas por departamento (el texto copiado al cerrar la quincena; `null` es "Sin departamento").
async fn horas_extra(
    conexion: &mut MySqlConnection,
    desde: chrono::NaiveDate,
    hasta: chrono::NaiveDate,
    nombre_del_filtro: Option<&str>,
) -> Result<Vec<HorasExtraDeDepartamento>, ErrorApi> {
    let filas = repo::horas_extra_pagadas(conexion, desde, hasta, nombre_del_filtro).await?;
    let mut grupos: Vec<HorasExtraDeDepartamento> = filas
        .into_iter()
        .map(|fila| HorasExtraDeDepartamento {
            departamento: fila.departamento.unwrap_or_else(|| SIN_DEPARTAMENTO.to_string()),
            horas: a_texto(fila.horas),
            monto_pagado: a_texto(fila.monto),
        })
        .collect();
    grupos.sort_by(|a, b| a.departamento.cmp(&b.departamento));
    Ok(grupos)
}

/// Personas con más de 30 días de vacaciones (de mayor a menor) y con saldo negativo (de menor a mayor).
async fn saldos(conexion: &mut MySqlConnection, departamento_id: Option<u64>) -> Result<SaldosVigilados, ErrorApi> {
    let personas = repo::personas_con_saldo(conexion, departamento_id).await?;
    let ids: Vec<u64> = personas.iter().map(|persona| persona.id).collect();
    let datos = repo_saldo::saldos_de(conexion, &ids).await?;
    let mut mas_de_30: Vec<(Decimal, SaldoDePersona)> = Vec::new();
    let mut negativos: Vec<(Decimal, SaldoDePersona)> = Vec::new();
    for persona in personas {
        let Some(datos) = datos.get(&persona.id) else { continue };
        // Se decide con el valor redondeado a 2 decimales, el mismo que se muestra.
        let disponibles = saldo_calculado(datos).disponibles.round_dp(2);
        if disponibles > Decimal::from(SALDO_ALTO) {
            mas_de_30.push((disponibles, saldo_de_persona(persona, disponibles)));
        } else if disponibles < Decimal::ZERO {
            negativos.push((disponibles, saldo_de_persona(persona, disponibles)));
        }
    }
    mas_de_30.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.persona.nombre_completo.cmp(&b.1.persona.nombre_completo)));
    negativos.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.persona.nombre_completo.cmp(&b.1.persona.nombre_completo)));
    Ok(SaldosVigilados {
        mas_de_30: mas_de_30.into_iter().map(|(_, saldo)| saldo).collect(),
        negativos: negativos.into_iter().map(|(_, saldo)| saldo).collect(),
    })
}

/// Une a la persona con su saldo ya redondeado.
fn saldo_de_persona(persona: FilaPersonaConSaldo, disponibles: Decimal) -> SaldoDePersona {
    SaldoDePersona {
        persona: PersonaResumen { id: persona.id, nombre_completo: persona.nombre_completo },
        departamento: resumen_de(persona.departamento_id, persona.departamento_nombre),
        disponibles: a_texto(disponibles),
    }
}

/// Solicitudes pendientes: total, cuántas pasan de 48 horas y la lista de esas, la más vieja primero.
async fn pendientes(conexion: &mut MySqlConnection, departamento_id: Option<u64>) -> Result<Pendientes, ErrorApi> {
    let filas = repo::solicitudes_pendientes(conexion, departamento_id).await?;
    let ahora = Utc::now().naive_utc();
    let total = filas.len();
    let antiguas: Vec<SolicitudAntigua> =
        filas.into_iter().filter(|fila| mas_de_dos_dias(fila.enviada_en, ahora)).map(|fila| solicitud_antigua(fila, ahora)).collect();
    Ok(Pendientes { total, mas_de_2_dias: antiguas.len(), antiguas })
}

/// Convierte la fila en la solicitud antigua que se envía, con el momento de envío en UTC con `Z`.
fn solicitud_antigua(fila: FilaPendiente, ahora: NaiveDateTime) -> SolicitudAntigua {
    SolicitudAntigua {
        id: fila.id,
        persona: PersonaResumen { id: fila.persona_id, nombre_completo: fila.persona_nombre },
        departamento: DepartamentoResumen { id: fila.departamento_id, nombre: fila.departamento_nombre },
        tipo: fila.tipo,
        estado: fila.estado,
        enviada_en: fila.enviada_en.format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string(),
        dias_esperando: dias_esperando(fila.enviada_en, ahora),
    }
}
