//! Patrón Servicio (capa de aplicación): valida los filtros de la consulta, convierte los días de Panamá a UTC,
//! decide si se oculta al Admin y arma la respuesta. El SQL vive en `repo` y los textos en `catalogo`.

use chrono::{Duration, NaiveDate, NaiveDateTime};

use crate::auditoria::catalogo::{self, Categoria};
use crate::auditoria::modelo::{ConsultaAuditoria, EventoAuditado, FilaEvento, PaginaAuditoria, PersonaConRol};
use crate::auditoria::repo::{self, FiltrosAuditoria};
use crate::error::ErrorApi;
use crate::estado::EstadoApp;
use crate::fechas::zona_panama;
use crate::roles::Rol;
use crate::solicitudes::modelo::PersonaResumen;
use crate::usuarios::servicio::validar_paginacion;

/// Instante UTC en que empieza el día de Panamá dado (00:00 de Panamá = 05:00 UTC).
fn inicio_del_dia_en_utc(dia: NaiveDate) -> NaiveDateTime {
    dia.and_hms_opt(0, 0, 0)
        .and_then(|medianoche| medianoche.and_local_timezone(zona_panama()).single())
        .map_or_else(|| dia.and_time(chrono::NaiveTime::MIN), |instante| instante.naive_utc())
}

/// Valida y convierte la consulta en filtros para el repositorio; devuelve también (página, por página).
fn preparar_filtros(consulta: ConsultaAuditoria, rol_actor: Rol) -> Result<(FiltrosAuditoria, u64, u64), ErrorApi> {
    let (pagina, por_pagina) = validar_paginacion(consulta.pagina, consulta.por_pagina)?;
    let acciones = match consulta.tipo.as_deref() {
        Some(tipo) => Some(catalogo::acciones_de(Categoria::desde_codigo(tipo)?)),
        None => None,
    };
    if let (Some(desde), Some(hasta)) = (consulta.desde, consulta.hasta) {
        if desde > hasta {
            return Err(ErrorApi::Validacion {
                codigo: "rango_invalido",
                mensaje: "La fecha inicial no puede ser posterior a la final.".into(),
            });
        }
    }
    let filtros = FiltrosAuditoria {
        persona_id: consulta.persona_id,
        acciones,
        desde_utc: consulta.desde.map(inicio_del_dia_en_utc),
        hasta_utc_exclusivo: consulta.hasta.map(|dia| inicio_del_dia_en_utc(dia + Duration::days(1))),
        ocultar_admin: rol_actor != Rol::Admin,
    };
    Ok((filtros, pagina, por_pagina))
}

/// Convierte una fila de la base en el evento del contrato (texto y categoría salen del catálogo).
fn armar_evento(fila: FilaEvento) -> Result<EventoAuditado, ErrorApi> {
    let actor = match (fila.actor_id, fila.actor_nombre, fila.actor_rol) {
        (Some(id), Some(nombre_completo), Some(rol)) => {
            let rol = Rol::try_from(rol).map_err(|error| ErrorApi::Interno(anyhow::anyhow!(error)))?;
            Some(PersonaConRol { id, nombre_completo, rol })
        }
        _ => None,
    };
    let en_nombre_de = match (fila.en_nombre_de_id, fila.en_nombre_de_nombre) {
        (Some(id), Some(nombre_completo)) => Some(PersonaResumen { id, nombre_completo }),
        _ => None,
    };
    Ok(EventoAuditado {
        id: fila.id,
        fecha_hora: fila.creado_en.format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string(),
        accion_texto: catalogo::texto_de(&fila.accion),
        categoria: catalogo::categoria_de(&fila.accion).codigo(),
        accion: fila.accion,
        entidad: fila.entidad,
        entidad_id: fila.entidad_id,
        actor,
        en_nombre_de,
        ip: fila.ip,
        valor_anterior: fila.valor_anterior,
        valor_nuevo: fila.valor_nuevo,
    })
}

/// Consulta una página de eventos con los filtros pedidos; a RRHH no se le muestra ni se le cuenta lo del Admin.
pub async fn consultar(estado: &EstadoApp, rol_actor: Rol, consulta: ConsultaAuditoria) -> Result<PaginaAuditoria, ErrorApi> {
    let (filtros, pagina, por_pagina) = preparar_filtros(consulta, rol_actor)?;
    let total = repo::contar_eventos(&estado.pool, &filtros).await?;
    let total_paginas = if total == 0 { 1 } else { total.div_ceil(por_pagina) };
    let filas = repo::listar_eventos(&estado.pool, &filtros, por_pagina, (pagina - 1).saturating_mul(por_pagina)).await?;
    let eventos = filas.into_iter().map(armar_evento).collect::<Result<Vec<_>, _>>()?;
    Ok(PaginaAuditoria { eventos, pagina, por_pagina, total, total_paginas })
}

/// Personas para el filtro "Persona"; a RRHH no se le incluye a los Admin.
pub async fn personas(estado: &EstadoApp, rol_actor: Rol) -> Result<Vec<PersonaConRol>, ErrorApi> {
    repo::listar_personas(&estado.pool, rol_actor == Rol::Admin).await
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_dia_de_panama_empieza_a_las_cinco_utc() {
        let dia = NaiveDate::from_ymd_opt(2026, 12, 6).unwrap();
        assert_eq!(inicio_del_dia_en_utc(dia).to_string(), "2026-12-06 05:00:00");
    }
}
