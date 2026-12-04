//! Patrón Recolector (Gateway de lectura): reúne, para una persona y una quincena, solo lo que ya está decidido
//! (solicitudes aprobadas, incidencias injustificadas, tramos de horas extra confirmados) y lo convierte en los datos
//! que pide el cálculo puro, anotando de qué registros sale cada cantidad. Cada fecha usa el horario que regía ese día.

use std::collections::HashMap;

use chrono::NaiveDate;
use rust_decimal::Decimal;

use super::calculo::{ClaseLinea, DatosQuincenaEmpleado};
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
use crate::solicitudes::reglas::{con_primer_horario_desde_siempre, dias_de_cupo, horario_en};
use crate::solicitudes::servicio::a_vigencias;

/// Datos del cálculo de una persona con los registros que originan cada línea.
#[derive(Debug, Clone)]
pub struct DatosConOrigenes {
    pub datos: DatosQuincenaEmpleado,
    /// Configuración con los días por mes y por quincena del horario de la persona.
    pub configuracion: ConfiguracionPlanilla,
    /// Código del tipo de jornada del horario ("diurna", ...).
    pub tipo_jornada: &'static str,
    pub origenes: HashMap<ClaseLinea, Vec<Origen>>,
    pub advertencias: Vec<String>,
}

/// Un origen que sí cuenta en el pago.
fn origen(tipo_registro: TipoRegistro, registro_id: u64, fecha: NaiveDate) -> Origen {
    Origen { tipo_registro, registro_id, fecha, con_efecto: true }
}

/// Recolecta lo decidido de la persona en la quincena `q`. La persona debe tener salario y departamento.
pub async fn datos_de_persona(
    conexion: &mut sqlx::MySqlConnection,
    persona: &PersonaPlanilla,
    q: Quincena,
    cfg: &ConfiguracionPlanilla,
) -> Result<DatosConOrigenes, ErrorApi> {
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
    let horario = horario_en(&horarios, referencia)
        .ok_or_else(|| ErrorApi::Interno(anyhow::anyhow!("el departamento {departamento_id} no tiene horario")))?;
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

    // Solicitudes aprobadas: vacaciones (días laborables, los feriados cuentan) y permisos sin goce.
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
            ("permiso_horas", Some(false)) => {
                let (Some(inicio), Some(fin)) = (solicitud.hora_inicio, solicitud.hora_fin) else { continue };
                let minutos = (fin - inicio).num_minutes().rem_euclid(24 * 60);
                datos.horas_permiso_sin_goce += Decimal::from(minutos) / Decimal::from(60);
                origenes
                    .entry(ClaseLinea::PermisoHoras)
                    .or_default()
                    .push(origen(TipoRegistro::Solicitud, solicitud.id, solicitud.fecha_inicio));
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
        datos.minutos_tardanza_injustificada += Decimal::from(minutos.unwrap_or(0));
        origenes.entry(ClaseLinea::Tardanza).or_default().push(origen(TipoRegistro::Incidencia, incidencia_id, fecha));
    }

    // Horas extra: cada tramo congelado cuenta en su fecha con el valor de la hora del horario de ese día.
    let mut monto_horas_extra = Decimal::ZERO;
    for tramo in repo::tramos_confirmados_entre(&mut *conexion, persona.id, q.inicio(), q.fin()).await? {
        let Some(horario_del_tramo) = horario_en(&horarios, tramo.fecha) else { continue };
        let jornada = deducir_tipo_jornada(horario_del_tramo.entrada, horario_del_tramo.salida);
        let valor = valor_hora(salario, horario_del_tramo.dias_laborables.len(), jornada);
        monto_horas_extra += tramo.horas.normalize() * tramo.factor_total.normalize() * valor;
        datos.horas_extra += tramo.horas.normalize();
        origenes.entry(ClaseLinea::HorasExtra).or_default().push(origen(TipoRegistro::TramoHorasExtra, tramo.id, tramo.fecha));
    }
    datos.monto_horas_extra = monto_horas_extra;

    Ok(DatosConOrigenes { datos, configuracion, tipo_jornada: tipo.codigo(), origenes, advertencias })
}
