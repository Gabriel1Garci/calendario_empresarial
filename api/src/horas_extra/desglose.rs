//! Patrón Fachada de cálculo: reúne lo que necesita el cálculo puro (recargos guardados, horario y feriados del
//! departamento, horas ya confirmadas de la persona) con pocas consultas para uno o varios registros, y entrega los
//! tramos. Lo usan la presentación (registros pendientes) y la confirmación (al congelar los tramos).

use std::collections::hash_map::Entry;
use std::collections::{HashMap, HashSet};

use chrono::{Duration, NaiveDate, NaiveDateTime};
use rust_decimal::Decimal;

use super::calculo::{calcular_horas_extra, validar_fuera_de_horario, CalendarioDepartamento, Tramo};
use super::jornada::deducir_tipo_jornada;
use super::modelo::HorasExtraFila;
use super::recargos::ConfiguracionRecargos;
use super::reglas::{acumulado_previo, rango_de_semanas, valor_hora};
use super::repo;
use crate::catalogos;
use crate::departamentos::repo as repo_departamentos;
use crate::error::ErrorApi;
use crate::feriados::repo as repo_feriados;
use crate::solicitudes::reglas::{con_primer_horario_desde_siempre, horario_en, HorarioVigencia};
use crate::solicitudes::servicio::a_vigencias;

/// Lo que se necesita de un registro para calcular su desglose. `por_calcular` dice si hay que contar las horas ya
/// confirmadas de la persona (un registro pendiente); uno confirmado trae sus tramos guardados y no se recalcula.
#[derive(Debug, Clone)]
pub struct DatosDelRegistro {
    pub persona_id: u64,
    pub departamento_id: u64,
    pub inicio: NaiveDateTime,
    pub fin: NaiveDateTime,
    pub salario: Option<Decimal>,
    pub por_calcular: bool,
}

impl From<&HorasExtraFila> for DatosDelRegistro {
    /// Datos de cálculo de una fila: el salario es el actual de la persona.
    fn from(fila: &HorasExtraFila) -> Self {
        DatosDelRegistro {
            persona_id: fila.persona_id,
            departamento_id: fila.departamento_id,
            inicio: fila.inicio,
            fin: fila.fin,
            salario: fila.salario_mensual,
            por_calcular: fila.estado.esta_pendiente(),
        }
    }
}

/// Datos compartidos por todos los registros de una consulta: se piden una vez y no una por registro.
pub struct Contexto {
    recargos: ConfiguracionRecargos,
    horarios: HashMap<u64, Vec<HorarioVigencia>>,
    feriados: HashSet<NaiveDate>,
    confirmadas: HashMap<u64, HashMap<NaiveDate, Decimal>>,
}

impl Contexto {
    /// Horario del departamento del registro que rige en la fecha de inicio (la jornada del art. 33 es la de ese día).
    fn horario_de(&self, registro: &DatosDelRegistro) -> Option<&HorarioVigencia> {
        horario_en(self.horarios.get(&registro.departamento_id)?, registro.inicio.date())
    }

    /// Horarios del departamento (con el primero rigiendo también hacia atrás) y feriados, para el tipo de día de cada fecha.
    fn calendario_de(&self, registro: &DatosDelRegistro) -> CalendarioDepartamento {
        CalendarioDepartamento {
            horarios: self.horarios.get(&registro.departamento_id).cloned().unwrap_or_default(),
            feriados: self.feriados.clone(),
        }
    }

    /// Comprueba que el registro siga fuera del horario con lo vigente hoy (un feriado desactivado o un horario
    /// nuevo pueden haberlo vuelto laborable); si no, 409 `horas_extra_dentro_del_horario`.
    pub fn comprobar_fuera_de_horario(&self, registro: &DatosDelRegistro) -> Result<(), ErrorApi> {
        validar_fuera_de_horario(registro.inicio, registro.fin, &self.calendario_de(registro)).map_err(|error| match error {
            ErrorApi::Validacion { mensaje, .. } => ErrorApi::Conflicto {
                codigo: "horas_extra_dentro_del_horario",
                mensaje: format!("{mensaje} Ya no se pueden confirmar; rechaza el registro."),
            },
            otro => otro,
        })
    }

    /// Valor de la hora ordinaria con el salario actual; `None` si no tiene salario o no hay horario.
    pub fn valor_hora_de(&self, registro: &DatosDelRegistro) -> Option<Decimal> {
        let horario = self.horario_de(registro)?;
        let jornada = deducir_tipo_jornada(horario.entrada, horario.salida);
        Some(valor_hora(registro.salario?, horario.dias_laborables.len(), jornada))
    }

    /// Tramos del registro con los recargos vigentes y las horas ya confirmadas; `None` si el departamento no tenía
    /// horario ese día. Sin salario los montos salen en cero (quien presenta los oculta).
    pub fn calcular(&self, registro: &DatosDelRegistro) -> Result<Option<Vec<Tramo>>, ErrorApi> {
        let Some(horario) = self.horario_de(registro) else { return Ok(None) };
        let calendario = self.calendario_de(registro);
        let acumulado = acumulado_previo(self.confirmadas.get(&registro.persona_id).unwrap_or(&HashMap::new()));
        let jornada = deducir_tipo_jornada(horario.entrada, horario.salida);
        let valor = self.valor_hora_de(registro).unwrap_or(Decimal::ZERO);
        let desglose =
            calcular_horas_extra(registro.inicio, registro.fin, jornada, valor, &calendario, &acumulado, &self.recargos)
                .map_err(|error| ErrorApi::Interno(anyhow::anyhow!("cálculo de horas extra inválido: {error}")))?;
        Ok(Some(desglose.tramos))
    }
}

/// Carga el contexto de los registros: recargos, feriados y horarios una vez, y las horas confirmadas una vez por
/// persona (solo de quienes tienen registros por calcular). La conexión ya debe tener tomados los bloqueos que
/// necesite el llamador, para que la lectura vea lo que otra transacción confirmó.
pub async fn cargar_contexto(
    conexion: &mut sqlx::MySqlConnection,
    registros: &[DatosDelRegistro],
) -> Result<Contexto, ErrorApi> {
    let recargos = catalogos::repo::leer_recargos(&mut *conexion).await?;
    let mut horarios = HashMap::new();
    let mut confirmadas = HashMap::new();
    let (Some(primero), Some(ultimo)) =
        (registros.iter().map(|registro| registro.inicio.date()).min(), registros.iter().map(|registro| registro.fin.date()).max())
    else {
        return Ok(Contexto { recargos, horarios, feriados: HashSet::new(), confirmadas });
    };
    let feriados = repo_feriados::feriados_activos_entre(&mut *conexion, primero - Duration::days(1), ultimo).await?;
    for registro in registros {
        if let Entry::Vacant(vacio) = horarios.entry(registro.departamento_id) {
            let filas = repo_departamentos::horarios_del_departamento(&mut *conexion, registro.departamento_id).await?;
            vacio.insert(con_primer_horario_desde_siempre(&a_vigencias(&filas)));
        }
    }
    // Rango de semanas por persona: del lunes más temprano al domingo más tardío de sus registros por calcular.
    let mut rangos: HashMap<u64, (NaiveDate, NaiveDate)> = HashMap::new();
    for registro in registros.iter().filter(|registro| registro.por_calcular) {
        let (desde, hasta) = rango_de_semanas(registro.inicio, registro.fin);
        let rango = rangos.entry(registro.persona_id).or_insert((desde, hasta));
        *rango = (rango.0.min(desde), rango.1.max(hasta));
    }
    for (persona_id, (desde, hasta)) in rangos {
        let por_fecha = repo::horas_confirmadas_por_fecha(&mut *conexion, persona_id, desde, hasta).await?;
        confirmadas.insert(persona_id, por_fecha);
    }
    Ok(Contexto { recargos, horarios, feriados, confirmadas })
}
