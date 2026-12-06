//! Reglas puras de las solicitudes (sin base de datos ni HTTP). Patrones: máquina de estados
//! (`siguiente_estado`) y funciones puras de validación (franjas, superposición, cupos y mensajes).

use std::collections::{HashMap, HashSet};

use chrono::{Datelike, Duration, NaiveDate, NaiveTime, Timelike, Weekday};
use serde::{Serialize, Serializer};

use crate::departamentos::reglas::hora_a_texto;
use crate::error::ErrorApi;
use crate::roles::Rol;

/// Mensaje de devolución cuando la persona cambió de departamento con una solicitud pendiente.
pub const MENSAJE_CAMBIO_DE_DEPARTAMENTO: &str = "Cambiaste de departamento; vuelve a enviarla.";

/// Minutos que dura una franja de permiso por horas.
const MINUTOS_POR_FRANJA: i64 = 30;
/// Minutos de un día completo.
const MINUTOS_POR_DIA: i64 = 24 * 60;

// ---------------------------------------------------------------------------
// Tipos y estados
// ---------------------------------------------------------------------------

/// Tipo de solicitud; coincide con el `ENUM` de la columna `solicitudes.tipo`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TipoSolicitud {
    Vacaciones,
    PermisoDia,
    PermisoHoras,
}

impl TipoSolicitud {
    /// Código de texto que se guarda en la base y viaja en el JSON.
    pub fn codigo(self) -> &'static str {
        match self {
            TipoSolicitud::Vacaciones => "vacaciones",
            TipoSolicitud::PermisoDia => "permiso_dia",
            TipoSolicitud::PermisoHoras => "permiso_horas",
        }
    }

    /// Lee un código; si es desconocido responde 400 `tipo_invalido`.
    pub fn desde_codigo(codigo: &str) -> Result<Self, ErrorApi> {
        [TipoSolicitud::Vacaciones, TipoSolicitud::PermisoDia, TipoSolicitud::PermisoHoras]
            .into_iter()
            .find(|tipo| tipo.codigo() == codigo)
            .ok_or_else(|| ErrorApi::Validacion {
                codigo: "tipo_invalido",
                mensaje: "El tipo debe ser vacaciones, permiso_dia o permiso_horas.".into(),
            })
    }

    /// Indica si ocupa días completos (vacaciones y permiso de día) en vez de franjas horarias.
    pub fn es_por_dia(self) -> bool {
        self != TipoSolicitud::PermisoHoras
    }
}

impl TryFrom<String> for TipoSolicitud {
    type Error = String;

    /// Convierte el texto de la columna `tipo` (sqlx no lee el ENUM de MariaDB directo al enum, como en `Rol`).
    fn try_from(texto: String) -> Result<Self, Self::Error> {
        Self::desde_codigo(&texto).map_err(|_| format!("tipo de solicitud desconocido: {texto}"))
    }
}

/// Estado de una solicitud; coincide con el `ENUM` de la columna `solicitudes.estado`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EstadoSolicitud {
    PendienteSupervisor,
    PendienteRrhh,
    Aprobada,
    Rechazada,
    Devuelta,
    Cancelada,
}

impl EstadoSolicitud {
    /// Código de texto que se guarda en la base y viaja en el JSON.
    pub fn codigo(self) -> &'static str {
        match self {
            EstadoSolicitud::PendienteSupervisor => "pendiente_supervisor",
            EstadoSolicitud::PendienteRrhh => "pendiente_rrhh",
            EstadoSolicitud::Aprobada => "aprobada",
            EstadoSolicitud::Rechazada => "rechazada",
            EstadoSolicitud::Devuelta => "devuelta",
            EstadoSolicitud::Cancelada => "cancelada",
        }
    }

    /// Lee un código; si es desconocido responde 400 `estado_invalido`.
    pub fn desde_codigo(codigo: &str) -> Result<Self, ErrorApi> {
        [
            EstadoSolicitud::PendienteSupervisor,
            EstadoSolicitud::PendienteRrhh,
            EstadoSolicitud::Aprobada,
            EstadoSolicitud::Rechazada,
            EstadoSolicitud::Devuelta,
            EstadoSolicitud::Cancelada,
        ]
        .into_iter()
        .find(|estado| estado.codigo() == codigo)
        .ok_or_else(|| ErrorApi::Validacion { codigo: "estado_invalido", mensaje: "El estado no es válido.".into() })
    }

    /// Una solicitud activa ocupa el tiempo de la persona: pendientes o aprobada.
    pub fn es_activa(self) -> bool {
        matches!(self, EstadoSolicitud::PendienteSupervisor | EstadoSolicitud::PendienteRrhh | EstadoSolicitud::Aprobada)
    }

    /// Nombre legible para los mensajes al usuario.
    fn legible(self) -> &'static str {
        match self {
            EstadoSolicitud::PendienteSupervisor => "pendiente del supervisor",
            EstadoSolicitud::PendienteRrhh => "pendiente de RRHH",
            EstadoSolicitud::Aprobada => "aprobada",
            EstadoSolicitud::Rechazada => "rechazada",
            EstadoSolicitud::Devuelta => "devuelta",
            EstadoSolicitud::Cancelada => "cancelada",
        }
    }
}

impl TryFrom<String> for EstadoSolicitud {
    type Error = String;

    /// Convierte el texto de la columna `estado` (sqlx no lee el ENUM de MariaDB directo al enum, como en `Rol`).
    fn try_from(texto: String) -> Result<Self, Self::Error> {
        Self::desde_codigo(&texto).map_err(|_| format!("estado de solicitud desconocido: {texto}"))
    }
}

// ---------------------------------------------------------------------------
// Máquina de estados
// ---------------------------------------------------------------------------

/// Acciones que pueden cambiar el estado de una solicitud.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccionSolicitud {
    AprobarSupervisor,
    AprobarRrhh { departamento_sin_supervisor: bool },
    Rechazar { por_rrhh: bool, departamento_sin_supervisor: bool },
    Devolver,
    Cancelar,
    Reenviar,
}

/// Estado que resulta de aplicar `accion` a una solicitud en estado `actual`; si no se permite, 409 `transicion_invalida`.
pub fn siguiente_estado(actual: EstadoSolicitud, accion: AccionSolicitud) -> Result<EstadoSolicitud, ErrorApi> {
    use AccionSolicitud as A;
    use EstadoSolicitud as E;
    let resultado = match (actual, accion) {
        (E::PendienteSupervisor, A::AprobarSupervisor) => Some(E::PendienteRrhh),
        (E::PendienteRrhh, A::AprobarRrhh { .. }) => Some(E::Aprobada),
        // Departamento sin supervisor: RRHH decide directamente la solicitud que quedó huérfana.
        (E::PendienteSupervisor, A::AprobarRrhh { departamento_sin_supervisor: true }) => Some(E::Aprobada),
        // En "pendiente del supervisor" rechaza el supervisor, o RRHH si el departamento no tiene supervisor.
        (E::PendienteSupervisor, A::Rechazar { por_rrhh, departamento_sin_supervisor })
            if !por_rrhh || departamento_sin_supervisor =>
        {
            Some(E::Rechazada)
        }
        (E::PendienteRrhh, A::Rechazar { por_rrhh: true, .. }) => Some(E::Rechazada),
        (E::PendienteSupervisor | E::PendienteRrhh, A::Devolver) => Some(E::Devuelta),
        (E::PendienteSupervisor | E::PendienteRrhh | E::Devuelta | E::Aprobada, A::Cancelar) => Some(E::Cancelada),
        // El servicio reemplaza este estado por el inicial que corresponda al reenviar.
        (E::Devuelta, A::Reenviar) => Some(E::PendienteSupervisor),
        _ => None,
    };
    resultado.ok_or_else(|| ErrorApi::Conflicto {
        codigo: "transicion_invalida",
        mensaje: format!("La solicitud está {} y no admite esta acción.", actual.legible()),
    })
}

/// Estado con el que nace una solicitud según el rol de quien la pide.
pub fn estado_inicial(rol: Rol, departamento_tiene_supervisor: bool) -> EstadoSolicitud {
    match rol {
        Rol::Rrhh => EstadoSolicitud::Aprobada,
        Rol::Supervisor => EstadoSolicitud::PendienteRrhh,
        _ if !departamento_tiene_supervisor => EstadoSolicitud::PendienteRrhh,
        _ => EstadoSolicitud::PendienteSupervisor,
    }
}

/// Una solicitud aprobada solo se puede cancelar antes de que empiece.
pub fn puede_cancelar_aprobada(fecha_inicio: NaiveDate, hoy: NaiveDate) -> bool {
    hoy < fecha_inicio
}

// ---------------------------------------------------------------------------
// Horarios, días de cupo y franjas
// ---------------------------------------------------------------------------

/// Horario de un departamento que rige desde `vigente_desde`; si `salida < entrada` cruza la medianoche.
#[derive(Clone, Debug)]
pub struct HorarioVigencia {
    pub vigente_desde: NaiveDate,
    pub dias_laborables: Vec<Weekday>,
    pub entrada: NaiveTime,
    pub salida: NaiveTime,
}

/// Horario vigente en `fecha`: el de `vigente_desde` más reciente que no pase de esa fecha.
pub fn horario_en(horarios: &[HorarioVigencia], fecha: NaiveDate) -> Option<&HorarioVigencia> {
    horarios.iter().filter(|horario| horario.vigente_desde <= fecha).max_by_key(|horario| horario.vigente_desde)
}

/// Los mismos horarios con el primero rigiendo también antes de su `vigente_desde`: para registrar hechos ya ocurridos
/// de fechas anteriores al primer horario, ese primer horario es la mejor información que hay.
pub fn con_primer_horario_desde_siempre(horarios: &[HorarioVigencia]) -> Vec<HorarioVigencia> {
    let primero = horarios.iter().map(|horario| horario.vigente_desde).min();
    horarios
        .iter()
        .cloned()
        .map(|mut horario| {
            if Some(horario.vigente_desde) == primero {
                horario.vigente_desde = NaiveDate::MIN;
            }
            horario
        })
        .collect()
}

/// Un día ocupa cupo si es laborable según el horario vigente ese día y no es feriado.
pub fn es_dia_de_cupo(horarios: &[HorarioVigencia], feriados: &HashSet<NaiveDate>, fecha: NaiveDate) -> bool {
    if feriados.contains(&fecha) {
        return false;
    }
    horario_en(horarios, fecha).is_some_and(|horario| horario.dias_laborables.contains(&fecha.weekday()))
}

/// Días de `desde` a `hasta` (ambos incluidos) que ocupan cupo.
pub fn dias_de_cupo(
    desde: NaiveDate,
    hasta: NaiveDate,
    horarios: &[HorarioVigencia],
    feriados: &HashSet<NaiveDate>,
) -> Vec<NaiveDate> {
    desde
        .iter_days()
        .take_while(|fecha| *fecha <= hasta)
        .filter(|fecha| es_dia_de_cupo(horarios, feriados, *fecha))
        .collect()
}

/// Minutos desde la medianoche hasta `hora`.
fn minutos_del_dia(hora: NaiveTime) -> i64 {
    i64::from(hora.hour() * 60 + hora.minute())
}

/// Minutos transcurridos desde `entrada` hasta `hora`, módulo 24 h (así funcionan los horarios que cruzan medianoche).
/// Un resultado de 0 en un extremo final se toma como 24 h completas (ver `franjas_de_permiso`).
fn minutos_desde_entrada(hora: NaiveTime, entrada: NaiveTime) -> i64 {
    (minutos_del_dia(hora) - minutos_del_dia(entrada)).rem_euclid(MINUTOS_POR_DIA)
}

/// Franjas de 30 minutos (por su hora de inicio) de un permiso por horas de `inicio` a `fin` dentro del horario.
pub fn franjas_de_permiso(inicio: NaiveTime, fin: NaiveTime, horario: &HorarioVigencia) -> Result<Vec<NaiveTime>, ErrorApi> {
    if ![inicio, fin].iter().all(|hora| hora.minute() % 30 == 0 && hora.second() == 0) {
        return Err(ErrorApi::Validacion {
            codigo: "horas_fuera_de_bloques",
            mensaje: "Las horas deben caer en punto o y media (minuto :00 o :30).".into(),
        });
    }
    // Un extremo final que coincide con la entrada (0 minutos) es el cierre de la jornada completa de 24 h.
    let como_final = |minutos: i64| if minutos == 0 { MINUTOS_POR_DIA } else { minutos };
    let duracion_jornada = como_final(minutos_desde_entrada(horario.salida, horario.entrada));
    let desde = minutos_desde_entrada(inicio, horario.entrada);
    let hasta = como_final(minutos_desde_entrada(fin, horario.entrada));
    if !(desde < hasta && hasta <= duracion_jornada) {
        return Err(ErrorApi::Validacion {
            codigo: "fuera_de_horario",
            mensaje: format!(
                "El permiso debe quedar dentro de tu horario ({} a {}).",
                hora_a_texto(horario.entrada),
                hora_a_texto(horario.salida)
            ),
        });
    }
    if desde == 0 && hasta == duracion_jornada {
        return Err(ErrorApi::Validacion {
            codigo: "permiso_de_jornada_completa",
            mensaje: "Para ausentarte toda la jornada pide un permiso de día completo.".into(),
        });
    }
    let cantidad = (hasta - desde) / MINUTOS_POR_FRANJA;
    Ok((0..cantidad).map(|i| inicio + Duration::minutes(i * MINUTOS_POR_FRANJA)).collect())
}

// ---------------------------------------------------------------------------
// Superposición y cupos
// ---------------------------------------------------------------------------

/// Unidad de cupo: un día completo (`franja` en `None`) o una franja de 30 minutos de un día.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct UnidadCupo {
    pub fecha: NaiveDate,
    pub franja: Option<NaiveTime>,
}

/// Solicitud activa de una persona, con lo mínimo necesario para detectar superposiciones.
#[derive(Clone, Debug)]
pub struct SolicitudActiva {
    pub tipo: TipoSolicitud,
    pub fecha_inicio: NaiveDate,
    pub fecha_fin: NaiveDate,
    /// Franjas ocupadas, cada una con su día (un permiso por horas puede abarcar varios días).
    pub franjas: Vec<(NaiveDate, NaiveTime)>,
}

/// Verdadero si `nueva` comparte algún día con una existente; la única excepción son dos permisos por horas
/// que no coinciden en ningún (día, franja): los de varios días pueden compartir franjas en días distintos.
pub fn se_superpone(nueva: &SolicitudActiva, existentes: &[SolicitudActiva]) -> bool {
    existentes.iter().any(|existente| {
        let comparten_dia = nueva.fecha_inicio <= existente.fecha_fin && existente.fecha_inicio <= nueva.fecha_fin;
        if !comparten_dia {
            return false;
        }
        let ambas_por_horas = nueva.tipo == TipoSolicitud::PermisoHoras && existente.tipo == TipoSolicitud::PermisoHoras;
        !ambas_por_horas || nueva.franjas.iter().any(|ocupada| existente.franjas.contains(ocupada))
    })
}

/// Primera unidad (en orden de fecha y franja) cuya ocupación ya alcanzó el límite.
pub fn primera_unidad_llena(
    unidades: &[UnidadCupo],
    ocupacion: &HashMap<UnidadCupo, u32>,
    limite: u32,
) -> Option<UnidadCupo> {
    unidades_ordenadas(unidades).into_iter().find(|unidad| ocupacion.get(unidad).copied().unwrap_or(0) >= limite)
}

/// Copia de las unidades ordenada por fecha y franja (el día completo va antes que sus franjas).
fn unidades_ordenadas(unidades: &[UnidadCupo]) -> Vec<UnidadCupo> {
    let mut ordenadas = unidades.to_vec();
    ordenadas.sort_by_key(|unidad| (unidad.fecha, unidad.franja));
    ordenadas
}

// ---------------------------------------------------------------------------
// Mensajes
// ---------------------------------------------------------------------------

/// Fecha como `DD/MM/AAAA`.
fn fecha_a_texto(fecha: NaiveDate) -> String {
    fecha.format("%d/%m/%Y").to_string()
}

/// Mensaje cuando una solicitud pendiente queda devuelta porque su día o franja se llenó.
pub fn mensaje_devolucion(unidad: UnidadCupo) -> String {
    match unidad.franja {
        None => format!(
            "El día {} ya no está disponible en tu departamento. Ajusta las fechas y vuelve a enviarla.",
            fecha_a_texto(unidad.fecha)
        ),
        Some(franja) => format!(
            "La franja de las {} del {} ya no está disponible en tu departamento. Ajusta las horas y vuelve a enviarla.",
            hora_a_texto(franja),
            fecha_a_texto(unidad.fecha)
        ),
    }
}

/// Mensaje (409 `dia_no_disponible`) cuando al pedir ya no hay cupo en un día o franja.
pub fn mensaje_no_disponible_al_pedir(unidad: UnidadCupo) -> String {
    mensaje_devolucion(unidad).replace("vuelve a enviarla", "vuelve a intentarlo")
}

/// Mensaje (409 `cupo_lleno`) cuando RRHH intenta aprobar y el día o la franja ya está llena.
pub fn mensaje_cupo_lleno_al_aprobar(unidad: UnidadCupo) -> String {
    match unidad.franja {
        None => format!("No se puede aprobar: el día {} ya alcanzó el límite del departamento.", fecha_a_texto(unidad.fecha)),
        Some(franja) => format!(
            "No se puede aprobar: la franja de las {} del {} ya alcanzó el límite del departamento.",
            hora_a_texto(franja),
            fecha_a_texto(unidad.fecha)
        ),
    }
}

// ---------------------------------------------------------------------------
// Aviso de ausencia total
// ---------------------------------------------------------------------------

/// Aviso informativo de que, si se aprueba, ese día o franja habrá `personas` ausentes en el departamento.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct AvisoTotal {
    pub fecha: NaiveDate,
    #[serde(serialize_with = "serializar_franja")]
    pub franja: Option<NaiveTime>,
    pub personas: u32,
}

/// Escribe la franja como "HH:MM", o null si es un día completo.
fn serializar_franja<S: Serializer>(franja: &Option<NaiveTime>, serializador: S) -> Result<S::Ok, S::Error> {
    match franja {
        Some(hora) => serializador.serialize_str(&hora_a_texto(*hora)),
        None => serializador.serialize_none(),
    }
}

/// Unidad con más personas ausentes si se aprueba la solicitud (la solicitud misma cuenta 1); en empate, la primera.
///
/// En un día completo se suman las aprobadas de día y la franja más ocupada de ese día: no se conoce la
/// identidad de las personas, así que sumar todas las franjas contaría varias veces a la misma persona.
pub fn aviso_total(
    unidades: &[UnidadCupo],
    fuera_por_dia: &HashMap<NaiveDate, u32>,
    fuera_por_franja: &HashMap<(NaiveDate, NaiveTime), u32>,
) -> Option<AvisoTotal> {
    let mut mejor: Option<AvisoTotal> = None;
    for unidad in unidades_ordenadas(unidades) {
        let por_horas = match unidad.franja {
            Some(franja) => fuera_por_franja.get(&(unidad.fecha, franja)).copied().unwrap_or(0),
            None => fuera_por_franja
                .iter()
                .filter(|((fecha, _), _)| *fecha == unidad.fecha)
                .map(|(_, personas)| *personas)
                .max()
                .unwrap_or(0),
        };
        let personas = fuera_por_dia.get(&unidad.fecha).copied().unwrap_or(0) + por_horas + 1;
        if mejor.as_ref().is_none_or(|actual| personas > actual.personas) {
            mejor = Some(AvisoTotal { fecha: unidad.fecha, franja: unidad.franja, personas });
        }
    }
    mejor
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn f(texto: &str) -> NaiveDate {
        NaiveDate::parse_from_str(texto, "%Y-%m-%d").unwrap()
    }
    fn h(texto: &str) -> NaiveTime {
        NaiveTime::parse_from_str(texto, "%H:%M").unwrap()
    }
    fn lun_vie() -> Vec<Weekday> {
        vec![Weekday::Mon, Weekday::Tue, Weekday::Wed, Weekday::Thu, Weekday::Fri]
    }
    fn lun_a_sab() -> Vec<Weekday> {
        [lun_vie(), vec![Weekday::Sat]].concat()
    }
    fn vigencia(desde: &str, dias: Vec<Weekday>, entrada: &str, salida: &str) -> HorarioVigencia {
        HorarioVigencia { vigente_desde: f(desde), dias_laborables: dias, entrada: h(entrada), salida: h(salida) }
    }
    fn activa(tipo: TipoSolicitud, inicio: &str, fin: &str, franjas: &[&str]) -> SolicitudActiva {
        SolicitudActiva {
            tipo,
            fecha_inicio: f(inicio),
            fecha_fin: f(fin),
            franjas: franjas.iter().map(|franja| (f(inicio), h(franja))).collect(),
        }
    }

    #[test]
    fn el_primer_horario_rige_tambien_antes_de_su_fecha() {
        let horarios = [
            vigencia("2026-03-01", lun_vie(), "08:00", "17:00"),
            vigencia("2026-06-01", lun_a_sab(), "07:00", "15:00"),
        ];
        assert!(horario_en(&horarios, f("2026-02-01")).is_none());
        let extendidos = con_primer_horario_desde_siempre(&horarios);
        assert_eq!(horario_en(&extendidos, f("2026-02-01")).unwrap().entrada, h("08:00"));
        assert_eq!(horario_en(&extendidos, f("2026-04-01")).unwrap().entrada, h("08:00"));
        assert_eq!(horario_en(&extendidos, f("2026-06-01")).unwrap().entrada, h("07:00"));
        assert!(con_primer_horario_desde_siempre(&[]).is_empty());
    }

    #[test]
    fn flujo_normal_y_transiciones_invalidas() {
        use AccionSolicitud::*;
        use EstadoSolicitud::*;
        assert_eq!(siguiente_estado(PendienteSupervisor, AprobarSupervisor).unwrap(), PendienteRrhh);
        assert_eq!(siguiente_estado(PendienteRrhh, AprobarRrhh { departamento_sin_supervisor: false }).unwrap(), Aprobada);
        assert_eq!(siguiente_estado(PendienteSupervisor, AprobarRrhh { departamento_sin_supervisor: true }).unwrap(), Aprobada);
        assert!(siguiente_estado(PendienteSupervisor, AprobarRrhh { departamento_sin_supervisor: false }).is_err());
        assert_eq!(siguiente_estado(Aprobada, Cancelar).unwrap(), Cancelada);
        assert_eq!(siguiente_estado(Devuelta, Reenviar).unwrap(), PendienteSupervisor);
        let Err(ErrorApi::Conflicto { codigo, mensaje }) = siguiente_estado(Rechazada, Cancelar) else { panic!() };
        assert_eq!(codigo, "transicion_invalida");
        assert_eq!(mensaje, "La solicitud está rechazada y no admite esta acción.");
        assert!(siguiente_estado(Devuelta, Devolver).is_err());
        assert!(siguiente_estado(PendienteRrhh, Rechazar { por_rrhh: false, departamento_sin_supervisor: false }).is_err());
    }

    #[test]
    fn estado_inicial_segun_rol() {
        assert_eq!(estado_inicial(Rol::Colaborador, true), EstadoSolicitud::PendienteSupervisor);
        assert_eq!(estado_inicial(Rol::Colaborador, false), EstadoSolicitud::PendienteRrhh);
        assert_eq!(estado_inicial(Rol::Supervisor, true), EstadoSolicitud::PendienteRrhh);
        assert_eq!(estado_inicial(Rol::Rrhh, true), EstadoSolicitud::Aprobada);
    }

    #[test]
    fn dias_de_cupo_saltan_fin_de_semana_y_feriados() {
        let horarios = [vigencia("2026-01-01", lun_vie(), "08:00", "17:00")];
        let feriados = HashSet::from([f("2027-03-03")]);
        assert_eq!(
            dias_de_cupo(f("2027-03-01"), f("2027-03-07"), &horarios, &feriados),
            vec![f("2027-03-01"), f("2027-03-02"), f("2027-03-04"), f("2027-03-05")]
        );
    }

    #[test]
    fn el_horario_de_cada_fecha_es_el_vigente_en_esa_fecha() {
        let horarios = [
            vigencia("2026-01-01", lun_vie(), "08:00", "17:00"),
            vigencia("2027-03-04", lun_a_sab(), "08:00", "16:00"),
        ];
        assert!(!es_dia_de_cupo(&horarios, &HashSet::new(), f("2027-02-27"))); // sábado con el horario viejo
        assert!(es_dia_de_cupo(&horarios, &HashSet::new(), f("2027-03-06"))); // sábado con el nuevo
    }

    #[test]
    fn franjas_dentro_del_horario() {
        let diurno = vigencia("2026-01-01", lun_vie(), "08:00", "17:00");
        assert_eq!(franjas_de_permiso(h("09:00"), h("10:30"), &diurno).unwrap(), vec![h("09:00"), h("09:30"), h("10:00")]);
        assert!(matches!(franjas_de_permiso(h("07:30"), h("09:00"), &diurno), Err(ErrorApi::Validacion { codigo: "fuera_de_horario", .. })));
        assert!(matches!(franjas_de_permiso(h("09:15"), h("10:00"), &diurno), Err(ErrorApi::Validacion { codigo: "horas_fuera_de_bloques", .. })));
        assert!(matches!(franjas_de_permiso(h("10:00"), h("10:00"), &diurno), Err(ErrorApi::Validacion { codigo: "fuera_de_horario", .. })));
        assert!(matches!(franjas_de_permiso(h("08:00"), h("17:00"), &diurno), Err(ErrorApi::Validacion { codigo: "permiso_de_jornada_completa", .. })));
    }

    #[test]
    fn franjas_en_horario_que_cruza_medianoche() {
        let nocturno = vigencia("2026-01-01", lun_vie(), "22:00", "06:00");
        assert_eq!(
            franjas_de_permiso(h("23:00"), h("01:00"), &nocturno).unwrap(),
            vec![h("23:00"), h("23:30"), h("00:00"), h("00:30")]
        );
        assert!(franjas_de_permiso(h("21:00"), h("23:00"), &nocturno).is_err());
        assert!(franjas_de_permiso(h("05:00"), h("07:00"), &nocturno).is_err());
    }

    #[test]
    fn superposicion_de_solicitudes() {
        let vac = activa(TipoSolicitud::Vacaciones, "2027-03-01", "2027-03-05", &[]);
        assert!(se_superpone(&activa(TipoSolicitud::PermisoDia, "2027-03-03", "2027-03-03", &[]), &[vac]));
        let p1 = activa(TipoSolicitud::PermisoHoras, "2027-03-02", "2027-03-02", &["09:00", "09:30"]);
        assert!(se_superpone(&activa(TipoSolicitud::PermisoHoras, "2027-03-02", "2027-03-02", &["09:30", "10:00"]), std::slice::from_ref(&p1)));
        assert!(!se_superpone(&activa(TipoSolicitud::PermisoHoras, "2027-03-02", "2027-03-02", &["14:00"]), &[p1]));
    }

    #[test]
    fn permisos_por_horas_de_varios_dias_se_comparan_por_dia_y_franja() {
        let dia = |texto: &str, franja: &str| (f(texto), h(franja));
        let lun_mar = SolicitudActiva {
            tipo: TipoSolicitud::PermisoHoras,
            fecha_inicio: f("2027-03-01"),
            fecha_fin: f("2027-03-02"),
            franjas: vec![dia("2027-03-01", "09:00"), dia("2027-03-02", "09:00")],
        };
        let mie_jue = SolicitudActiva {
            tipo: TipoSolicitud::PermisoHoras,
            fecha_inicio: f("2027-03-03"),
            fecha_fin: f("2027-03-04"),
            franjas: vec![dia("2027-03-03", "09:00"), dia("2027-03-04", "09:00")],
        };
        let mar_mie = SolicitudActiva {
            tipo: TipoSolicitud::PermisoHoras,
            fecha_inicio: f("2027-03-02"),
            fecha_fin: f("2027-03-03"),
            franjas: vec![dia("2027-03-02", "09:00"), dia("2027-03-03", "09:00")],
        };
        assert!(!se_superpone(&mie_jue, std::slice::from_ref(&lun_mar)));
        assert!(se_superpone(&mar_mie, &[lun_mar]));
    }

    #[test]
    fn rangos_que_se_tocan_sin_compartir_dia_laboral_no_se_superponen() {
        // Viernes a sábado (solo ocupa el viernes) contra sábado a lunes (solo ocupa el lunes), a la misma hora.
        let viernes_sabado = SolicitudActiva {
            tipo: TipoSolicitud::PermisoHoras,
            fecha_inicio: f("2027-03-05"),
            fecha_fin: f("2027-03-06"),
            franjas: vec![(f("2027-03-05"), h("09:00"))],
        };
        let sabado_lunes = SolicitudActiva {
            tipo: TipoSolicitud::PermisoHoras,
            fecha_inicio: f("2027-03-06"),
            fecha_fin: f("2027-03-08"),
            franjas: vec![(f("2027-03-08"), h("09:00"))],
        };
        assert!(!se_superpone(&sabado_lunes, &[viernes_sabado]));
    }

    #[test]
    fn mensajes_con_fecha_y_franja() {
        let dia = UnidadCupo { fecha: f("2027-03-03"), franja: None };
        assert_eq!(mensaje_devolucion(dia), "El día 03/03/2027 ya no está disponible en tu departamento. Ajusta las fechas y vuelve a enviarla.");
        let franja = UnidadCupo { fecha: f("2027-03-03"), franja: Some(h("10:00")) };
        assert_eq!(mensaje_devolucion(franja), "La franja de las 10:00 del 03/03/2027 ya no está disponible en tu departamento. Ajusta las horas y vuelve a enviarla.");
        assert_eq!(mensaje_cupo_lleno_al_aprobar(dia), "No se puede aprobar: el día 03/03/2027 ya alcanzó el límite del departamento.");
        assert_eq!(mensaje_no_disponible_al_pedir(dia), "El día 03/03/2027 ya no está disponible en tu departamento. Ajusta las fechas y vuelve a intentarlo.");
    }

    #[test]
    fn primera_unidad_llena_y_aviso_total() {
        let (d1, d2) = (UnidadCupo { fecha: f("2027-03-01"), franja: None }, UnidadCupo { fecha: f("2027-03-02"), franja: None });
        let ocupacion = HashMap::from([(d2, 1)]);
        assert_eq!(primera_unidad_llena(&[d1, d2], &ocupacion, 1), Some(d2));
        assert_eq!(primera_unidad_llena(&[d1, d2], &ocupacion, 2), None);
        let aviso = aviso_total(&[d1, d2], &HashMap::from([(f("2027-03-02"), 1)]), &HashMap::from([((f("2027-03-02"), h("09:00")), 2)])).unwrap();
        assert_eq!((aviso.fecha, aviso.franja, aviso.personas), (f("2027-03-02"), None, 4));
    }

    #[test]
    fn cancelar_aprobada_solo_antes_del_inicio() {
        assert!(puede_cancelar_aprobada(f("2027-03-02"), f("2027-03-01")));
        assert!(!puede_cancelar_aprobada(f("2027-03-01"), f("2027-03-01")));
    }

    #[test]
    fn codigos_de_tipo_y_estado_van_y_vienen() {
        assert_eq!(TipoSolicitud::desde_codigo("permiso_horas").unwrap(), TipoSolicitud::PermisoHoras);
        assert!(matches!(TipoSolicitud::desde_codigo("otro"), Err(ErrorApi::Validacion { codigo: "tipo_invalido", .. })));
        assert_eq!(EstadoSolicitud::try_from("devuelta".to_string()), Ok(EstadoSolicitud::Devuelta));
        assert!(EstadoSolicitud::PendienteRrhh.es_activa() && !EstadoSolicitud::Cancelada.es_activa());
    }

    #[test]
    fn aviso_serializa_la_franja_como_hora_o_null() {
        let franja = AvisoTotal { fecha: f("2027-03-02"), franja: Some(h("09:30")), personas: 2 };
        assert_eq!(serde_json::to_string(&franja).unwrap(), r#"{"fecha":"2027-03-02","franja":"09:30","personas":2}"#);
        let dia = AvisoTotal { fecha: f("2027-03-02"), franja: None, personas: 1 };
        assert_eq!(serde_json::to_string(&dia).unwrap(), r#"{"fecha":"2027-03-02","franja":null,"personas":1}"#);
    }
}
