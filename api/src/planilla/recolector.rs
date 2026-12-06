//! Patrón Recolector (Gateway de lectura): reúne, para una persona y una quincena, solo lo que ya está decidido
//! (solicitudes aprobadas, incidencias injustificadas, tramos de horas extra confirmados) y lo convierte en los datos
//! que pide el cálculo puro, anotando de qué registros sale cada cantidad. Cada fecha usa el horario que regía ese día.

use std::collections::{BTreeMap, HashMap, HashSet};

use chrono::NaiveDate;
use rust_decimal::Decimal;

use super::calculo::{AjusteQuincenaAnterior, ClaseLinea, DatosQuincenaEmpleado};
use super::configuracion::ConfiguracionPlanilla;
use super::dias::{dias_pagables, fechas_laborables_entre};
pub use super::modelo::{Origen, TipoRegistro};
use super::modelo::PersonaPlanilla;
use super::quincena::Quincena;
use super::repo;
use crate::departamentos::repo as repo_departamentos;
use crate::error::ErrorApi;
use crate::feriados::repo as repo_feriados;
use crate::horas_extra::jornada::{deducir_tipo_jornada, horas_de_jornada_para_planilla};
use crate::horas_extra::reglas::valor_hora;
use crate::solicitudes::reglas::{con_primer_horario_desde_siempre, dias_de_cupo, horario_en, HorarioVigencia};
use crate::solicitudes::servicio::a_vigencias;

/// Un ajuste por registros tardíos con los registros que lo originan (cada ajuste lleva solo los suyos).
#[derive(Debug, Clone)]
pub struct AjusteConOrigenes {
    pub ajuste: AjusteQuincenaAnterior,
    pub origenes: Vec<Origen>,
}

/// Datos del cálculo de una persona con los registros que originan cada línea.
#[derive(Debug, Clone)]
pub struct DatosConOrigenes {
    pub datos: DatosQuincenaEmpleado,
    /// Configuración con los días por mes y por quincena del horario de la persona.
    pub configuracion: ConfiguracionPlanilla,
    /// Código del tipo de jornada del horario ("diurna", ...).
    pub tipo_jornada: &'static str,
    /// Orígenes por clase de línea (los de los ajustes van aparte, en `ajustes`).
    pub origenes: HashMap<ClaseLinea, Vec<Origen>>,
    /// Ajustes por registros tardíos de quincenas ya cerradas, con sus orígenes (los mismos de `datos`).
    pub ajustes: Vec<AjusteConOrigenes>,
    pub advertencias: Vec<String>,
}

/// Un origen que sí cuenta en el pago.
fn origen(tipo_registro: TipoRegistro, registro_id: u64, fecha: NaiveDate) -> Origen {
    Origen { tipo_registro, registro_id, fecha, con_efecto: true }
}

/// Un origen que no cambia el pago (vacaciones y permisos con goce de una quincena ya atendida).
fn origen_sin_efecto(tipo_registro: TipoRegistro, registro_id: u64, fecha: NaiveDate) -> Origen {
    Origen { tipo_registro, registro_id, fecha, con_efecto: false }
}

/// Agrega una advertencia una sola vez.
fn advertir(advertencias: &mut Vec<String>, texto: &str) {
    if !advertencias.iter().any(|existente| existente == texto) {
        advertencias.push(texto.to_string());
    }
}

const SIN_HORAS_DEL_PERMISO: &str = "Un permiso por horas sin goce no tiene hora de inicio o de fin: no se descontó.";
const SIN_MINUTOS_DE_TARDANZA: &str = "Una tardanza no tiene los minutos registrados: no se descontó.";

/// Horas entre dos horas del día (pasa la medianoche si la salida es menor que la entrada).
fn horas_entre(inicio: chrono::NaiveTime, fin: chrono::NaiveTime) -> Decimal {
    let minutos = (fin - inicio).num_minutes().rem_euclid(24 * 60);
    Decimal::from(minutos) / Decimal::from(60)
}

/// Monto de un tramo congelado de horas extra: horas × factor × valor de la hora del horario de su fecha.
fn monto_de_tramo(salario: Decimal, horarios: &[HorarioVigencia], tramo: &repo::TramoConfirmado) -> Option<Decimal> {
    let horario = horario_en(horarios, tramo.fecha)?;
    let jornada = deducir_tipo_jornada(horario.entrada, horario.salida);
    let valor = valor_hora(salario, horario.dias_laborables.len(), jornada);
    Some(tramo.horas.normalize() * tramo.factor_total.normalize() * valor)
}

/// Recolecta lo decidido de la persona en la quincena `q`. La persona debe tener salario y departamento.
/// Devuelve `None` si el departamento no tiene ningún horario (no se puede calcular).
pub async fn datos_de_persona(
    conexion: &mut sqlx::MySqlConnection,
    persona: &PersonaPlanilla,
    q: Quincena,
    cfg: &ConfiguracionPlanilla,
) -> Result<Option<DatosConOrigenes>, ErrorApi> {
    let (Some(salario), Some(departamento_id)) = (persona.salario_mensual, persona.departamento_id) else {
        return Err(ErrorApi::Validacion {
            codigo: "persona_incompleta",
            mensaje: "La persona necesita salario y departamento para calcular su recibo.".into(),
        });
    };
    let horarios = con_primer_horario_desde_siempre(&a_vigencias(
        &repo_departamentos::horarios_del_departamento(&mut *conexion, departamento_id).await?,
    ));
    // Los días por mes salen del horario vigente al inicio de la quincena (o en el ingreso, si es posterior).
    let referencia = persona.fecha_ingreso.map_or(q.inicio(), |ingreso| ingreso.max(q.inicio()));
    let Some(horario) = horario_en(&horarios, referencia) else { return Ok(None) };
    let configuracion = cfg.con_dias_laborables(horario.dias_laborables.len());
    let tipo = deducir_tipo_jornada(horario.entrada, horario.salida);
    let feriados = repo_feriados::feriados_activos_entre(&mut *conexion, q.inicio(), q.fin()).await?;

    let mut advertencias = Vec::new();
    if persona.fecha_ingreso.is_none() {
        advertencias.push("Sin fecha de ingreso: se pagó la quincena completa.".to_string());
    }
    let mut origenes: HashMap<ClaseLinea, Vec<Origen>> = HashMap::new();
    let mut datos = DatosQuincenaEmpleado {
        salario_mensual: salario,
        horas_jornada: horas_de_jornada_para_planilla(tipo),
        dias_pagables: dias_pagables(q, persona.fecha_ingreso, &horarios, configuracion.dias_por_quincena),
        dias_vacaciones: Decimal::ZERO,
        monto_horas_extra: Decimal::ZERO,
        horas_extra: Decimal::ZERO,
        dias_ausencia_injustificada: Decimal::ZERO,
        minutos_tardanza_injustificada: Decimal::ZERO,
        horas_permiso_sin_goce: Decimal::ZERO,
        dias_permiso_sin_goce: Decimal::ZERO,
        ajustes_quincena_anterior: Vec::new(),
        bonos: Vec::new(),
    };

    // Solicitudes aprobadas: vacaciones (días laborables, los feriados cuentan) y permisos. Los permisos con goce no
    // cambian el pago, pero se anotan sin efecto (en la línea del salario) para que no salgan luego como tardíos.
    for solicitud in repo::solicitudes_aprobadas_entre(&mut *conexion, persona.id, q.inicio(), q.fin()).await? {
        let desde = solicitud.fecha_inicio.max(q.inicio());
        let hasta = solicitud.fecha_fin.min(q.fin());
        match (solicitud.tipo.as_str(), solicitud.con_goce) {
            ("vacaciones", _) => {
                for dia in fechas_laborables_entre(desde, hasta, &horarios) {
                    datos.dias_vacaciones += Decimal::ONE;
                    origenes.entry(ClaseLinea::Vacaciones).or_default().push(origen(TipoRegistro::Solicitud, solicitud.id, dia));
                }
            }
            ("permiso_dia", Some(false)) => {
                for dia in dias_de_cupo(desde, hasta, &horarios, &feriados) {
                    datos.dias_permiso_sin_goce += Decimal::ONE;
                    origenes.entry(ClaseLinea::PermisoDia).or_default().push(origen(TipoRegistro::Solicitud, solicitud.id, dia));
                }
            }
            ("permiso_dia", _) => {
                for dia in dias_de_cupo(desde, hasta, &horarios, &feriados) {
                    origenes
                        .entry(ClaseLinea::SalarioOrdinario)
                        .or_default()
                        .push(origen_sin_efecto(TipoRegistro::Solicitud, solicitud.id, dia));
                }
            }
            ("permiso_horas", Some(false)) => {
                let (Some(inicio), Some(fin)) = (solicitud.hora_inicio, solicitud.hora_fin) else {
                    advertir(&mut advertencias, SIN_HORAS_DEL_PERMISO);
                    continue;
                };
                // Las mismas horas se descuentan cada día laborable del permiso que cae dentro de la quincena.
                for dia in dias_de_cupo(desde, hasta, &horarios, &feriados) {
                    datos.horas_permiso_sin_goce += horas_entre(inicio, fin);
                    origenes
                        .entry(ClaseLinea::PermisoHoras)
                        .or_default()
                        .push(origen(TipoRegistro::Solicitud, solicitud.id, dia));
                }
            }
            ("permiso_horas", _) => {
                for dia in dias_de_cupo(desde, hasta, &horarios, &feriados) {
                    origenes
                        .entry(ClaseLinea::SalarioOrdinario)
                        .or_default()
                        .push(origen_sin_efecto(TipoRegistro::Solicitud, solicitud.id, dia));
                }
            }
            _ => {}
        }
    }

    // Incidencias injustificadas: cada día de ausencia y cada tardanza (en minutos).
    for (incidencia_id, fecha) in repo::ausencias_injustificadas_entre(&mut *conexion, persona.id, q.inicio(), q.fin()).await? {
        datos.dias_ausencia_injustificada += Decimal::ONE;
        origenes.entry(ClaseLinea::Ausencia).or_default().push(origen(TipoRegistro::Incidencia, incidencia_id, fecha));
    }
    for (incidencia_id, fecha, minutos) in repo::tardanzas_injustificadas_entre(&mut *conexion, persona.id, q.inicio(), q.fin()).await? {
        let Some(minutos) = minutos else {
            advertir(&mut advertencias, SIN_MINUTOS_DE_TARDANZA);
            continue;
        };
        datos.minutos_tardanza_injustificada += Decimal::from(minutos);
        origenes.entry(ClaseLinea::Tardanza).or_default().push(origen(TipoRegistro::Incidencia, incidencia_id, fecha));
    }

    // Horas extra: cada tramo congelado cuenta en su fecha con el valor de la hora del horario de ese día.
    let mut monto_horas_extra = Decimal::ZERO;
    for tramo in repo::tramos_confirmados_entre(&mut *conexion, persona.id, q.inicio(), q.fin()).await? {
        let Some(monto) = monto_de_tramo(salario, &horarios, &tramo) else { continue };
        monto_horas_extra += monto;
        datos.horas_extra += tramo.horas.normalize();
        origenes.entry(ClaseLinea::HorasExtra).or_default().push(origen(TipoRegistro::TramoHorasExtra, tramo.id, tramo.fecha));
    }
    datos.monto_horas_extra = monto_horas_extra;

    let contexto = ContextoAjustes { salario, horarios: &horarios, configuracion: &configuracion, horas_jornada: datos.horas_jornada };
    let ajustes = ajustes_tardios(&mut *conexion, persona, q, &contexto, &mut advertencias).await?;
    datos.ajustes_quincena_anterior = ajustes.iter().map(|ajuste| ajuste.ajuste.clone()).collect();

    Ok(Some(DatosConOrigenes { datos, configuracion, tipo_jornada: tipo.codigo(), origenes, ajustes, advertencias }))
}

/// Lo que hace falta para valorar un registro tardío con los valores de ahora.
struct ContextoAjustes<'a> {
    salario: Decimal,
    horarios: &'a [HorarioVigencia],
    configuracion: &'a ConfiguracionPlanilla,
    horas_jornada: Decimal,
}

impl ContextoAjustes<'_> {
    /// Valor de `dias` días de salario, sin redondear.
    fn por_dias(&self, dias: Decimal) -> Decimal {
        self.salario * dias / self.configuracion.dias_por_mes
    }

    /// Valor de `horas` horas de salario, sin redondear.
    fn por_horas(&self, horas: Decimal) -> Decimal {
        self.salario * horas / (self.configuracion.dias_por_mes * self.horas_jornada)
    }
}

/// Rubro de un ajuste tardío; el orden es el de las líneas del recibo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum ClaseAjuste {
    HorasExtra,
    Ausencia,
    Tardanza,
    PermisoHoras,
    PermisoDia,
    SinEfecto,
}

impl ClaseAjuste {
    /// Texto que sigue a "Ajuste de quincena anterior (...)" en el recibo.
    fn concepto(self) -> &'static str {
        match self {
            ClaseAjuste::HorasExtra => "Horas extra",
            ClaseAjuste::Ausencia => "Ausencia injustificada",
            ClaseAjuste::Tardanza => "Tardanza injustificada",
            ClaseAjuste::PermisoHoras => "Permiso sin goce (horas)",
            ClaseAjuste::PermisoDia => "Permiso sin goce (días)",
            ClaseAjuste::SinEfecto => "Vacaciones y permisos con goce (sin efecto en el pago)",
        }
    }
}

/// Monto y orígenes acumulados de un (quincena original, rubro).
#[derive(Default)]
struct Acumulado {
    monto: Decimal,
    origenes: Vec<Origen>,
}

/// Registros tardíos: quincenas cerradas del rango y lo que ya atendió alguna planilla cerrada.
struct Pendientes {
    cerradas: Vec<Quincena>,
    atendidos: HashSet<(String, u64, NaiveDate)>,
}

impl Pendientes {
    /// Quincena cerrada de la fecha si el registro de ese día aún no fue atendido por ninguna planilla cerrada.
    fn quincena_si_pendiente(&self, tipo: TipoRegistro, registro_id: u64, fecha: NaiveDate) -> Option<Quincena> {
        let quincena = Quincena::de_fecha(fecha);
        let atendido = self.atendidos.contains(&(tipo.codigo().to_string(), registro_id, fecha));
        (self.cerradas.contains(&quincena) && !atendido).then_some(quincena)
    }
}

/// Suma un monto (con signo) y su origen al ajuste de esa quincena y rubro.
fn acumular(
    ajustes: &mut BTreeMap<(Quincena, ClaseAjuste), Acumulado>,
    quincena: Quincena,
    clase: ClaseAjuste,
    monto: Decimal,
    origen: Origen,
) {
    let acumulado = ajustes.entry((quincena, clase)).or_default();
    acumulado.monto += monto;
    acumulado.origenes.push(origen);
}

/// Ajustes por registros con fecha en una quincena cerrada anterior a `q` (y no antes de la primera de la app) que
/// ninguna planilla cerrada atendió, valorados con los datos de ahora. Una línea por (quincena original, rubro);
/// vacaciones y permisos con goce no mueven dinero: quedan como un ajuste sin monto para no volver a salir.
async fn ajustes_tardios(
    conexion: &mut sqlx::MySqlConnection,
    persona: &PersonaPlanilla,
    q: Quincena,
    contexto: &ContextoAjustes<'_>,
    advertencias: &mut Vec<String>,
) -> Result<Vec<AjusteConOrigenes>, ErrorApi> {
    let Some(primera) = repo::inicio_de_primera_quincena(&mut *conexion).await? else { return Ok(Vec::new()) };
    let Some(hasta) = q.inicio().pred_opt().filter(|hasta| *hasta >= primera) else { return Ok(Vec::new()) };
    let pendientes = Pendientes {
        cerradas: repo::quincenas_cerradas_entre(&mut *conexion, primera, hasta).await?,
        atendidos: repo::origenes_atendidos_entre(&mut *conexion, persona.id, primera, hasta).await?,
    };
    if pendientes.cerradas.is_empty() {
        return Ok(Vec::new());
    }
    let feriados = repo_feriados::feriados_activos_entre(&mut *conexion, primera, hasta).await?;
    let mut ajustes: BTreeMap<(Quincena, ClaseAjuste), Acumulado> = BTreeMap::new();
    let por_aplicar = |tipo, id, fecha| pendientes.quincena_si_pendiente(tipo, id, fecha);

    for solicitud in repo::solicitudes_aprobadas_entre(&mut *conexion, persona.id, primera, hasta).await? {
        let desde = solicitud.fecha_inicio.max(primera);
        let hasta_solicitud = solicitud.fecha_fin.min(hasta);
        let (id, tipo) = (solicitud.id, TipoRegistro::Solicitud);
        match (solicitud.tipo.as_str(), solicitud.con_goce) {
            ("vacaciones", _) => {
                for dia in fechas_laborables_entre(desde, hasta_solicitud, contexto.horarios) {
                    if let Some(quincena) = por_aplicar(tipo, id, dia) {
                        acumular(&mut ajustes, quincena, ClaseAjuste::SinEfecto, Decimal::ZERO, origen_sin_efecto(tipo, id, dia));
                    }
                }
            }
            ("permiso_dia", con_goce) => {
                for dia in dias_de_cupo(desde, hasta_solicitud, contexto.horarios, &feriados) {
                    let Some(quincena) = por_aplicar(tipo, id, dia) else { continue };
                    if con_goce == Some(false) {
                        let monto = -contexto.por_dias(Decimal::ONE);
                        acumular(&mut ajustes, quincena, ClaseAjuste::PermisoDia, monto, origen(tipo, id, dia));
                    } else {
                        acumular(&mut ajustes, quincena, ClaseAjuste::SinEfecto, Decimal::ZERO, origen_sin_efecto(tipo, id, dia));
                    }
                }
            }
            ("permiso_horas", con_goce) => {
                let horas = solicitud.hora_inicio.zip(solicitud.hora_fin);
                for dia in dias_de_cupo(desde, hasta_solicitud, contexto.horarios, &feriados) {
                    let Some(quincena) = por_aplicar(tipo, id, dia) else { continue };
                    match (con_goce, horas) {
                        (Some(false), Some((inicio, fin))) => {
                            let monto = -contexto.por_horas(horas_entre(inicio, fin));
                            acumular(&mut ajustes, quincena, ClaseAjuste::PermisoHoras, monto, origen(tipo, id, dia));
                        }
                        (Some(false), None) => {
                            // Solo avisa si hay un día por aplicar, y una vez por permiso.
                            advertir(advertencias, SIN_HORAS_DEL_PERMISO);
                            break;
                        }
                        _ => acumular(&mut ajustes, quincena, ClaseAjuste::SinEfecto, Decimal::ZERO, origen_sin_efecto(tipo, id, dia)),
                    }
                }
            }
            _ => {}
        }
    }

    let incidencia = TipoRegistro::Incidencia;
    for (id, fecha) in repo::ausencias_injustificadas_entre(&mut *conexion, persona.id, primera, hasta).await? {
        if let Some(quincena) = por_aplicar(incidencia, id, fecha) {
            let monto = -contexto.por_dias(Decimal::ONE);
            acumular(&mut ajustes, quincena, ClaseAjuste::Ausencia, monto, origen(incidencia, id, fecha));
        }
    }
    for (id, fecha, minutos) in repo::tardanzas_injustificadas_entre(&mut *conexion, persona.id, primera, hasta).await? {
        let Some(quincena) = por_aplicar(incidencia, id, fecha) else { continue };
        let Some(minutos) = minutos else {
            advertir(advertencias, SIN_MINUTOS_DE_TARDANZA);
            continue;
        };
        let monto = -contexto.por_horas(Decimal::from(minutos) / Decimal::from(60));
        acumular(&mut ajustes, quincena, ClaseAjuste::Tardanza, monto, origen(incidencia, id, fecha));
    }
    for tramo in repo::tramos_confirmados_entre(&mut *conexion, persona.id, primera, hasta).await? {
        let tipo = TipoRegistro::TramoHorasExtra;
        let Some(quincena) = por_aplicar(tipo, tramo.id, tramo.fecha) else { continue };
        let Some(monto) = monto_de_tramo(contexto.salario, contexto.horarios, &tramo) else { continue };
        acumular(&mut ajustes, quincena, ClaseAjuste::HorasExtra, monto, origen(tipo, tramo.id, tramo.fecha));
    }

    Ok(ajustes
        .into_iter()
        .map(|((quincena_original, clase), acumulado)| AjusteConOrigenes {
            ajuste: AjusteQuincenaAnterior {
                quincena_original,
                concepto: clase.concepto().to_string(),
                monto: acumulado.monto,
            },
            origenes: acumulado.origenes,
        })
        .collect())
}
