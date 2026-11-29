//! Patrón Política de acceso (reglas puras): decide qué departamento puede mirar cada rol, quién ve el motivo
//! de un permiso y qué fechas de un evento caen dentro de la ventana. Sin base de datos ni HTTP.

use chrono::{Duration, NaiveDate, NaiveTime};
use serde::Serialize;

use crate::error::ErrorApi;
use crate::roles::Rol;
use crate::solicitudes::reglas::TipoSolicitud;

/// Qué parte de la empresa se muestra en el calendario.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Alcance {
    Departamento(u64),
    Empresa,
}

/// Alcance de quien consulta: colaborador y supervisor solo su departamento; RRHH y Gerencia toda la empresa o el pedido.
pub fn alcance(rol: Rol, propio: Option<u64>, pedido: Option<u64>) -> Result<Alcance, ErrorApi> {
    match rol {
        Rol::Colaborador | Rol::Supervisor => {
            let propio = propio.ok_or_else(ErrorApi::sin_departamento)?;
            match pedido {
                Some(otro) if otro != propio => Err(ErrorApi::Prohibido),
                _ => Ok(Alcance::Departamento(propio)),
            }
        }
        Rol::Rrhh | Rol::Gerencia => Ok(pedido.map_or(Alcance::Empresa, Alcance::Departamento)),
        Rol::Admin => Err(ErrorApi::Prohibido),
    }
}

/// Clase de evento del calendario; los códigos de las solicitudes no cambian y se suman los de incidencias y horas extra.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TipoEvento {
    Vacaciones,
    PermisoDia,
    PermisoHoras,
    Ausencia,
    Tardanza,
    HorasExtra,
}

impl From<TipoSolicitud> for TipoEvento {
    /// Cada tipo de solicitud tiene su par entre los eventos.
    fn from(tipo: TipoSolicitud) -> Self {
        match tipo {
            TipoSolicitud::Vacaciones => TipoEvento::Vacaciones,
            TipoSolicitud::PermisoDia => TipoEvento::PermisoDia,
            TipoSolicitud::PermisoHoras => TipoEvento::PermisoHoras,
        }
    }
}

/// Indica si quien consulta puede ver el tipo de permiso: lo propio, RRHH siempre y el supervisor asignado a ese departamento.
pub fn ve_tipo_de_permiso(rol: Rol, es_mio: bool, es_su_supervisor: bool) -> bool {
    es_mio || rol == Rol::Rrhh || (rol == Rol::Supervisor && es_su_supervisor)
}

/// Indica si el evento viaja a quien consulta: las tardanzas y horas extra solo las ven su dueño, el supervisor asignado, RRHH y Gerencia.
pub fn ve_registro(tipo: TipoEvento, rol: Rol, es_mio: bool, es_su_supervisor: bool) -> bool {
    match tipo {
        TipoEvento::Tardanza | TipoEvento::HorasExtra => {
            es_mio || matches!(rol, Rol::Rrhh | Rol::Gerencia) || (rol == Rol::Supervisor && es_su_supervisor)
        }
        _ => true,
    }
}

/// Hora en que debió empezar el turno de una tardanza: la llegada menos los minutos, con módulo de 24 horas (turno nocturno).
pub fn inicio_de_tardanza(llegada: NaiveTime, minutos: u32) -> NaiveTime {
    llegada.overflowing_sub_signed(Duration::minutes(i64::from(minutos))).0
}

/// Fechas de un evento que caen en la ventana: todos los días del rango en vacaciones, solo los de cupo en permisos.
pub fn fechas_visibles(
    tipo: TipoSolicitud,
    inicio: NaiveDate,
    fin: NaiveDate,
    dias_de_cupo: &[NaiveDate],
    desde: NaiveDate,
    hasta: NaiveDate,
) -> Vec<NaiveDate> {
    let primera = inicio.max(desde);
    let ultima = fin.min(hasta);
    match tipo {
        TipoSolicitud::Vacaciones => primera.iter_days().take_while(|fecha| *fecha <= ultima).collect(),
        TipoSolicitud::PermisoDia | TipoSolicitud::PermisoHoras => {
            dias_de_cupo.iter().copied().filter(|fecha| (primera..=ultima).contains(fecha)).collect()
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn fecha(texto: &str) -> NaiveDate {
        texto.parse().unwrap()
    }

    #[test]
    fn alcance_por_rol() {
        for rol in [Rol::Colaborador, Rol::Supervisor] {
            assert_eq!(alcance(rol, Some(2), None).unwrap(), Alcance::Departamento(2));
            assert_eq!(alcance(rol, Some(2), Some(2)).unwrap(), Alcance::Departamento(2));
            assert!(matches!(alcance(rol, Some(2), Some(3)), Err(ErrorApi::Prohibido)));
            assert!(matches!(alcance(rol, None, None), Err(ErrorApi::Conflicto { codigo: "sin_departamento", .. })));
        }
        for rol in [Rol::Rrhh, Rol::Gerencia] {
            assert_eq!(alcance(rol, None, None).unwrap(), Alcance::Empresa);
            assert_eq!(alcance(rol, Some(2), None).unwrap(), Alcance::Empresa);
            assert_eq!(alcance(rol, Some(2), Some(3)).unwrap(), Alcance::Departamento(3));
        }
        assert!(matches!(alcance(Rol::Admin, None, None), Err(ErrorApi::Prohibido)));
    }

    #[test]
    fn quien_ve_el_motivo() {
        // (rol, es_mio, es_su_supervisor) -> ve el tipo de permiso
        let tabla = [
            (Rol::Colaborador, true, true, true),
            (Rol::Colaborador, true, false, true),
            (Rol::Colaborador, false, true, false),
            (Rol::Gerencia, false, true, false),
            (Rol::Colaborador, false, false, false),
            (Rol::Supervisor, true, false, true),
            (Rol::Supervisor, false, true, true),
            (Rol::Supervisor, false, false, false),
            (Rol::Rrhh, true, false, true),
            (Rol::Rrhh, false, true, true),
            (Rol::Rrhh, false, false, true),
            (Rol::Gerencia, true, true, true),
            (Rol::Gerencia, false, true, false),
            (Rol::Gerencia, false, false, false),
        ];
        for (rol, es_mio, es_su_supervisor, esperado) in tabla {
            assert_eq!(ve_tipo_de_permiso(rol, es_mio, es_su_supervisor), esperado, "{rol:?} mio={es_mio} supervisor={es_su_supervisor}");
        }
    }

    #[test]
    fn quien_ve_cada_registro() {
        // (tipo, rol, es_mio, es_su_supervisor, ve el registro)
        let mut tabla = Vec::new();
        for tipo in [TipoEvento::Vacaciones, TipoEvento::PermisoDia, TipoEvento::PermisoHoras, TipoEvento::Ausencia] {
            for rol in [Rol::Colaborador, Rol::Supervisor, Rol::Rrhh, Rol::Gerencia] {
                for (es_mio, es_su_supervisor) in [(false, false), (true, false), (false, true), (true, true)] {
                    tabla.push((tipo, rol, es_mio, es_su_supervisor, true));
                }
            }
        }
        for tipo in [TipoEvento::Tardanza, TipoEvento::HorasExtra] {
            tabla.extend([
                (tipo, Rol::Colaborador, false, false, false),
                (tipo, Rol::Colaborador, false, true, false),
                (tipo, Rol::Colaborador, true, false, true),
                (tipo, Rol::Supervisor, false, false, false),
                (tipo, Rol::Supervisor, false, true, true),
                (tipo, Rol::Supervisor, true, false, true),
                (tipo, Rol::Rrhh, false, false, true),
                (tipo, Rol::Rrhh, true, false, true),
                (tipo, Rol::Gerencia, false, false, true),
                (tipo, Rol::Gerencia, false, true, true),
                (tipo, Rol::Gerencia, true, false, true),
            ]);
        }
        for (tipo, rol, es_mio, es_su_supervisor, esperado) in tabla {
            assert_eq!(ve_registro(tipo, rol, es_mio, es_su_supervisor), esperado, "{tipo:?} {rol:?} mio={es_mio} supervisor={es_su_supervisor}");
        }
    }

    #[test]
    fn la_tardanza_empieza_tantos_minutos_antes_de_la_llegada() {
        let hora = |texto: &str| NaiveTime::parse_from_str(texto, "%H:%M").unwrap();
        assert_eq!(inicio_de_tardanza(hora("08:20"), 20), hora("08:00"));
        // Turno nocturno: llega pasada la medianoche y el inicio cae la noche anterior (módulo 24 horas).
        assert_eq!(inicio_de_tardanza(hora("00:10"), 20), hora("23:50"));
        assert_eq!(inicio_de_tardanza(hora("00:00"), 0), hora("00:00"));
    }

    #[test]
    fn vacaciones_ocupan_todos_los_dias_del_rango() {
        let fechas = fechas_visibles(
            TipoSolicitud::Vacaciones,
            fecha("2027-02-26"),
            fecha("2027-03-08"),
            &[],
            fecha("2027-03-01"),
            fecha("2027-03-07"),
        );
        assert_eq!(fechas.len(), 7);
        assert_eq!(fechas.first(), Some(&fecha("2027-03-01")));
        assert_eq!(fechas.last(), Some(&fecha("2027-03-07")));
    }

    #[test]
    fn permiso_ocupa_solo_dias_de_cupo() {
        let cupo = [fecha("2027-02-28"), fecha("2027-03-02"), fecha("2027-03-03"), fecha("2027-03-09")];
        let fechas = fechas_visibles(
            TipoSolicitud::PermisoDia,
            fecha("2027-02-28"),
            fecha("2027-03-09"),
            &cupo,
            fecha("2027-03-01"),
            fecha("2027-03-07"),
        );
        assert_eq!(fechas, vec![fecha("2027-03-02"), fecha("2027-03-03")]);
        let sin_cupo = fechas_visibles(TipoSolicitud::PermisoHoras, fecha("2027-03-04"), fecha("2027-03-04"), &[], fecha("2027-03-01"), fecha("2027-03-07"));
        assert!(sin_cupo.is_empty());
    }
}
