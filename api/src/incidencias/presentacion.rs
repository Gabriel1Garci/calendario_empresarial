//! Patrón Ensamblador de DTO: arma las `Incidencia` que ve el cliente a partir de las filas de la base y sus días.
//! No depende de `servicio`.

use crate::departamentos::reglas::hora_a_texto;
use crate::error::ErrorApi;
use crate::incidencias::modelo::{DepartamentoResumen, Incidencia, IncidenciaFila, PersonaResumen};
use crate::incidencias::repo;

/// Arma las incidencias para el cliente, trayendo los días de todas con una sola consulta.
pub async fn armar_publicas(
    conexion: &mut sqlx::MySqlConnection,
    filas: Vec<IncidenciaFila>,
) -> Result<Vec<Incidencia>, ErrorApi> {
    let ids: Vec<u64> = filas.iter().map(|fila| fila.id).collect();
    let mut dias = repo::dias_de(conexion, &ids).await?;
    Ok(filas
        .into_iter()
        .map(|fila| Incidencia {
            dias: dias.remove(&fila.id).unwrap_or_default(),
            id: fila.id,
            tipo: fila.tipo,
            persona: PersonaResumen { id: fila.persona_id, nombre_completo: fila.persona_nombre },
            departamento: DepartamentoResumen { id: fila.departamento_id, nombre: fila.departamento_nombre },
            fecha_inicio: fila.fecha_inicio,
            fecha_fin: fila.fecha_fin,
            hora_llegada: fila.hora_llegada.map(hora_a_texto),
            minutos: fila.minutos,
            motivo: fila.motivo,
            comentario: fila.comentario,
            estado: fila.estado,
            registrada_por: PersonaResumen { id: fila.registrada_por_id, nombre_completo: fila.registrada_por_nombre },
            creada_en: fila.creado_en,
        })
        .collect())
}

/// Arma una sola incidencia para el cliente.
pub async fn armar_publica(conexion: &mut sqlx::MySqlConnection, fila: IncidenciaFila) -> Result<Incidencia, ErrorApi> {
    let mut armadas = armar_publicas(conexion, vec![fila]).await?;
    armadas.pop().ok_or_else(|| ErrorApi::Interno(anyhow::anyhow!("no se pudo armar la incidencia")))
}
