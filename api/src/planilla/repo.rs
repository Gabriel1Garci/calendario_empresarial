//! Patrón Repositorio: único lugar con el SQL de la planilla (`planillas`, `recibos`, `lineas_recibo`, `origenes_linea`
//! y `bonos`) y de las lecturas de los registros ya decididos que alimentan el cálculo. Los bloqueos se piden en este
//! orden: planilla, luego usuarios por id ascendente. Los borrados van siempre por los id leídos antes (nunca por un
//! rango que pueda no encontrar filas: un gap lock provocaría un deadlock).

use std::collections::{HashMap, HashSet};

use chrono::{NaiveDate, NaiveTime};
use rust_decimal::Decimal;
use sqlx::QueryBuilder;

use super::calculo::BonoCalculo;
use super::configuracion::ConfiguracionPlanilla;
use super::decimo::Partida;
use super::modelo::{
    BonoFila, LineaFila, NuevoRecibo, OrigenFila, PersonaPlanilla, PlanillaFila, ReciboFila, ReciboPropioFila,
};
use super::quincena::{MitadMes, Quincena};
use crate::error::ErrorApi;
use crate::incidencias::modelo::PersonaResumen;

/// Clave de `configuracion` donde RRHH guarda los parámetros de la planilla.
pub const CLAVE_CONFIGURACION: &str = "planilla";

/// Consulta base de una planilla (la configuración JSON se lee como texto).
const SELECCION_PLANILLA: &str = "SELECT id, tipo, anio, mes, mitad, partida, inicio, fin, estado, \
    CAST(configuracion AS CHAR) AS configuracion FROM planillas";

/// Parámetros de la planilla: los guardados o, si RRHH nunca los cambió, los de fábrica.
pub async fn leer_configuracion<'e, E: sqlx::MySqlExecutor<'e>>(
    ejecutor: E,
) -> Result<ConfiguracionPlanilla, ErrorApi> {
    let fila: Option<(String,)> = sqlx::query_as("SELECT CAST(valor AS CHAR) FROM configuracion WHERE clave = ?")
        .bind(CLAVE_CONFIGURACION)
        .fetch_optional(ejecutor)
        .await?;
    match fila {
        None => Ok(ConfiguracionPlanilla::default()),
        Some((texto,)) => serde_json::from_str(&texto)
            .map_err(|error| ErrorApi::Interno(anyhow::anyhow!("parámetros de planilla guardados inválidos: {error}"))),
    }
}

/// Igual que `leer_configuracion`, pero bloquea la fila hasta el final de la transacción (si existe).
pub async fn leer_configuracion_para_actualizar(
    conexion: &mut sqlx::MySqlConnection,
) -> Result<ConfiguracionPlanilla, ErrorApi> {
    let fila: Option<(String,)> =
        sqlx::query_as("SELECT CAST(valor AS CHAR) FROM configuracion WHERE clave = ? FOR UPDATE")
            .bind(CLAVE_CONFIGURACION)
            .fetch_optional(conexion)
            .await?;
    match fila {
        None => Ok(ConfiguracionPlanilla::default()),
        Some((texto,)) => serde_json::from_str(&texto)
            .map_err(|error| ErrorApi::Interno(anyhow::anyhow!("parámetros de planilla guardados inválidos: {error}"))),
    }
}

/// Guarda los parámetros de la planilla (inserta la fila o la reemplaza).
pub async fn guardar_configuracion(
    conexion: &mut sqlx::MySqlConnection,
    configuracion: &ConfiguracionPlanilla,
) -> Result<(), ErrorApi> {
    let texto = serde_json::to_string(configuracion)
        .map_err(|error| ErrorApi::Interno(anyhow::anyhow!("no se pudieron serializar los parámetros: {error}")))?;
    sqlx::query(
        "INSERT INTO configuracion (clave, valor, actualizado_en) VALUES (?, ?, UTC_TIMESTAMP(3)) \
         ON DUPLICATE KEY UPDATE valor = VALUES(valor), actualizado_en = VALUES(actualizado_en)",
    )
    .bind(CLAVE_CONFIGURACION)
    .bind(texto)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Bloquea `FOR UPDATE` a quienes pueden entrar (activos con rol colaborador, supervisor o RRHH) por id ascendente y
/// los devuelve con su departamento. El bloqueo va primero para que la lectura siguiente vea lo ya confirmado.
pub async fn personas_que_entran(conexion: &mut sqlx::MySqlConnection) -> Result<Vec<PersonaPlanilla>, ErrorApi> {
    sqlx::query(
        "SELECT id FROM usuarios WHERE activo = TRUE AND rol IN ('colaborador', 'supervisor', 'rrhh') ORDER BY id FOR UPDATE",
    )
    .execute(&mut *conexion)
    .await?;
    let personas = sqlx::query_as::<_, PersonaPlanilla>(
        "SELECT u.id, CONCAT(u.nombre, ' ', u.apellido) AS nombre_completo, u.cedula, u.departamento_id, \
         d.nombre AS departamento_nombre, u.fecha_ingreso, u.salario_mensual \
         FROM usuarios u LEFT JOIN departamentos d ON d.id = u.departamento_id \
         WHERE u.activo = TRUE AND u.rol IN ('colaborador', 'supervisor', 'rrhh') ORDER BY u.id",
    )
    .fetch_all(conexion)
    .await?;
    Ok(personas)
}

/// Planilla por id.
pub async fn buscar_planilla(conexion: &mut sqlx::MySqlConnection, id: u64) -> Result<Option<PlanillaFila>, ErrorApi> {
    let fila = sqlx::query_as::<_, PlanillaFila>(&format!("{SELECCION_PLANILLA} WHERE id = ?"))
        .bind(id)
        .fetch_optional(conexion)
        .await?;
    Ok(fila)
}

/// Planilla por id, bloqueada `FOR UPDATE` hasta el final de la transacción.
pub async fn buscar_planilla_para_actualizar(
    conexion: &mut sqlx::MySqlConnection,
    id: u64,
) -> Result<Option<PlanillaFila>, ErrorApi> {
    let fila = sqlx::query_as::<_, PlanillaFila>(&format!("{SELECCION_PLANILLA} WHERE id = ? FOR UPDATE"))
        .bind(id)
        .fetch_optional(conexion)
        .await?;
    Ok(fila)
}

/// Planillas del tipo dado (o todas), las más recientes primero.
pub async fn listar_planillas(
    conexion: &mut sqlx::MySqlConnection,
    tipo: Option<&str>,
) -> Result<Vec<PlanillaFila>, ErrorApi> {
    let filas = sqlx::query_as::<_, PlanillaFila>(&format!(
        "{SELECCION_PLANILLA} WHERE (? IS NULL OR tipo = ?) ORDER BY inicio DESC, id DESC"
    ))
    .bind(tipo)
    .bind(tipo)
    .fetch_all(conexion)
    .await?;
    Ok(filas)
}

/// Si ya hay una planilla de quincena en borrador.
pub async fn hay_quincena_en_borrador(conexion: &mut sqlx::MySqlConnection) -> Result<bool, ErrorApi> {
    let (cantidad,): (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM planillas WHERE tipo = 'quincena' AND estado = 'borrador'")
            .fetch_one(conexion)
            .await?;
    Ok(cantidad > 0)
}

/// Si ya existe una planilla de quincena que empieza ese día.
pub async fn existe_quincena(conexion: &mut sqlx::MySqlConnection, inicio: NaiveDate) -> Result<bool, ErrorApi> {
    let (cantidad,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM planillas WHERE tipo = 'quincena' AND inicio = ?")
        .bind(inicio)
        .fetch_one(conexion)
        .await?;
    Ok(cantidad > 0)
}

/// Inicio de la última quincena cerrada, si hay alguna.
pub async fn inicio_de_ultima_cerrada(conexion: &mut sqlx::MySqlConnection) -> Result<Option<NaiveDate>, ErrorApi> {
    let (inicio,): (Option<NaiveDate>,) =
        sqlx::query_as("SELECT MAX(inicio) FROM planillas WHERE tipo = 'quincena' AND estado = 'cerrada'")
            .fetch_one(conexion)
            .await?;
    Ok(inicio)
}

/// Quincenas en borrador que empiezan antes de `inicio` (las que faltan por cerrar), de la más vieja a la más nueva.
pub async fn quincenas_en_borrador_antes_de(
    conexion: &mut sqlx::MySqlConnection,
    inicio: NaiveDate,
) -> Result<Vec<Quincena>, ErrorApi> {
    let filas: Vec<(i16, u8, String)> = sqlx::query_as(
        "SELECT anio, mes, mitad FROM planillas WHERE tipo = 'quincena' AND estado = 'borrador' AND inicio < ? ORDER BY inicio",
    )
    .bind(inicio)
    .fetch_all(conexion)
    .await?;
    quincenas_de_filas(filas)
}

/// Convierte filas (año, mes, mitad) en quincenas.
fn quincenas_de_filas(filas: Vec<(i16, u8, String)>) -> Result<Vec<Quincena>, ErrorApi> {
    filas
        .into_iter()
        .map(|(anio, mes, mitad)| {
            let mitad = if mitad == "primera" { MitadMes::Primera } else { MitadMes::Segunda };
            Quincena::nueva(i32::from(anio), u32::from(mes), mitad)
        })
        .collect()
}

/// Inicio de la primera quincena de la app (la más antigua, en cualquier estado), si hay alguna.
pub async fn inicio_de_primera_quincena(conexion: &mut sqlx::MySqlConnection) -> Result<Option<NaiveDate>, ErrorApi> {
    let (inicio,): (Option<NaiveDate>,) =
        sqlx::query_as("SELECT MIN(inicio) FROM planillas WHERE tipo = 'quincena'").fetch_one(conexion).await?;
    Ok(inicio)
}

/// Quincenas cerradas que empiezan en `desde`..`hasta` (inclusive).
pub async fn quincenas_cerradas_entre(
    conexion: &mut sqlx::MySqlConnection,
    desde: NaiveDate,
    hasta: NaiveDate,
) -> Result<Vec<Quincena>, ErrorApi> {
    let filas: Vec<(i16, u8, String)> = sqlx::query_as(
        "SELECT anio, mes, mitad FROM planillas WHERE tipo = 'quincena' AND estado = 'cerrada' AND inicio BETWEEN ? AND ? \
         ORDER BY inicio",
    )
    .bind(desde)
    .bind(hasta)
    .fetch_all(conexion)
    .await?;
    quincenas_de_filas(filas)
}

/// Registros de la persona ya atendidos en una planilla cerrada (con o sin efecto en el pago), con fecha en el rango:
/// (tipo de registro, id, fecha). Lo que está aquí no vuelve a salir como ajuste.
pub async fn origenes_atendidos_entre(
    conexion: &mut sqlx::MySqlConnection,
    persona_id: u64,
    desde: NaiveDate,
    hasta: NaiveDate,
) -> Result<HashSet<(String, u64, NaiveDate)>, ErrorApi> {
    let filas: Vec<(String, u64, NaiveDate)> = sqlx::query_as(
        "SELECT o.tipo_registro, o.registro_id, o.fecha FROM origenes_linea o \
         JOIN lineas_recibo l ON l.id = o.linea_id JOIN recibos r ON r.id = l.recibo_id \
         JOIN planillas p ON p.id = r.planilla_id \
         WHERE p.estado = 'cerrada' AND r.persona_id = ? AND o.fecha BETWEEN ? AND ?",
    )
    .bind(persona_id)
    .bind(desde)
    .bind(hasta)
    .fetch_all(conexion)
    .await?;
    Ok(filas.into_iter().collect())
}

/// Si ya existe una planilla del XIII mes que empieza ese día.
pub async fn existe_decimo(conexion: &mut sqlx::MySqlConnection, inicio: NaiveDate) -> Result<bool, ErrorApi> {
    let (cantidad,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM planillas WHERE tipo = 'decimo' AND inicio = ?")
        .bind(inicio)
        .fetch_one(conexion)
        .await?;
    Ok(cantidad > 0)
}

/// Inserta la planilla de una partida del XIII mes en borrador y devuelve su id.
pub async fn insertar_decimo(
    conexion: &mut sqlx::MySqlConnection,
    partida: Partida,
    generada_por: u64,
) -> Result<u64, ErrorApi> {
    let resultado = sqlx::query(
        "INSERT INTO planillas (tipo, anio, partida, inicio, fin, estado, generada_por, generada_en, recalculada_en) \
         VALUES ('decimo', ?, ?, ?, ?, 'borrador', ?, UTC_TIMESTAMP(3), UTC_TIMESTAMP(3))",
    )
    .bind(partida.anio)
    .bind(partida.numero)
    .bind(partida.inicio())
    .bind(partida.fin())
    .bind(generada_por)
    .execute(conexion)
    .await?;
    Ok(resultado.last_insert_id())
}

/// De las quincenas dadas (en orden), las que ya son de la app (no anteriores a su primera quincena) y no están
/// cerradas. Sin ninguna quincena en la app, ninguna cuenta: todas son anteriores.
pub async fn quincenas_sin_cerrar_de(
    conexion: &mut sqlx::MySqlConnection,
    quincenas: &[Quincena],
) -> Result<Vec<Quincena>, ErrorApi> {
    let (Some(primera), Some(desde), Some(hasta)) =
        (inicio_de_primera_quincena(&mut *conexion).await?, quincenas.first(), quincenas.last())
    else {
        return Ok(Vec::new());
    };
    let cerradas = quincenas_cerradas_entre(conexion, desde.inicio(), hasta.inicio()).await?;
    Ok(quincenas.iter().copied().filter(|q| q.inicio() >= primera && !cerradas.contains(q)).collect())
}

/// Lo devengado (ingresos menos descuentos) por persona en las quincenas cerradas que empiezan en `desde`..`hasta`,
/// por (inicio de la quincena, persona).
pub async fn devengado_de_quincenas_cerradas(
    conexion: &mut sqlx::MySqlConnection,
    desde: NaiveDate,
    hasta: NaiveDate,
) -> Result<HashMap<(NaiveDate, u64), Decimal>, ErrorApi> {
    let filas: Vec<(NaiveDate, u64, Decimal)> = sqlx::query_as(
        "SELECT p.inicio, r.persona_id, r.total_ingresos - r.total_descuentos FROM recibos r \
         JOIN planillas p ON p.id = r.planilla_id \
         WHERE p.tipo = 'quincena' AND p.estado = 'cerrada' AND p.inicio BETWEEN ? AND ?",
    )
    .bind(desde)
    .bind(hasta)
    .fetch_all(conexion)
    .await?;
    Ok(filas.into_iter().map(|(inicio, persona, monto)| ((inicio, persona), monto)).collect())
}

/// Recibos de planillas cerradas de la persona con su planilla, primero los de planilla que termina más tarde.
pub async fn recibos_cerrados_de_persona(
    conexion: &mut sqlx::MySqlConnection,
    persona_id: u64,
) -> Result<Vec<ReciboPropioFila>, ErrorApi> {
    let filas = sqlx::query_as::<_, ReciboPropioFila>(
        "SELECT r.id AS recibo_id, r.neto, p.cerrada_en, p.id, p.tipo, p.anio, p.mes, p.mitad, p.partida, p.inicio, \
         p.fin, p.estado, NULL AS configuracion FROM recibos r JOIN planillas p ON p.id = r.planilla_id \
         WHERE r.persona_id = ? AND p.estado = 'cerrada' AND p.cerrada_en IS NOT NULL ORDER BY p.fin DESC, p.id DESC",
    )
    .bind(persona_id)
    .fetch_all(conexion)
    .await?;
    Ok(filas)
}

/// Id de la planilla cerrada a la que pertenece el recibo, si el recibo es de esa persona.
pub async fn planilla_cerrada_de_recibo(
    conexion: &mut sqlx::MySqlConnection,
    recibo_id: u64,
    persona_id: u64,
) -> Result<Option<u64>, ErrorApi> {
    let fila: Option<(u64,)> = sqlx::query_as(
        "SELECT r.planilla_id FROM recibos r JOIN planillas p ON p.id = r.planilla_id \
         WHERE r.id = ? AND r.persona_id = ? AND p.estado = 'cerrada'",
    )
    .bind(recibo_id)
    .bind(persona_id)
    .fetch_optional(conexion)
    .await?;
    Ok(fila.map(|(id,)| id))
}

/// Cierra la planilla guardando la copia de los parámetros que se usaron.
pub async fn marcar_cerrada(
    conexion: &mut sqlx::MySqlConnection,
    planilla_id: u64,
    cerrada_por: u64,
    configuracion: &ConfiguracionPlanilla,
) -> Result<(), ErrorApi> {
    let texto = serde_json::to_string(configuracion)
        .map_err(|error| ErrorApi::Interno(anyhow::anyhow!("no se pudo serializar la configuración: {error}")))?;
    sqlx::query(
        "UPDATE planillas SET estado = 'cerrada', configuracion = ?, cerrada_por = ?, cerrada_en = UTC_TIMESTAMP(3) WHERE id = ?",
    )
    .bind(texto)
    .bind(cerrada_por)
    .bind(planilla_id)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Copia en el recibo el saldo de vacaciones de la persona al cerrar.
pub async fn guardar_saldo_vacaciones(
    conexion: &mut sqlx::MySqlConnection,
    recibo_id: u64,
    saldo: Decimal,
) -> Result<(), ErrorApi> {
    sqlx::query("UPDATE recibos SET saldo_vacaciones = ? WHERE id = ?")
        .bind(saldo)
        .bind(recibo_id)
        .execute(conexion)
        .await?;
    Ok(())
}

/// Id y nombre de las personas dadas, por id ascendente.
pub async fn resumenes_de_personas(
    conexion: &mut sqlx::MySqlConnection,
    ids: &[u64],
) -> Result<Vec<PersonaResumen>, ErrorApi> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    // Solo se arma la lista de marcadores `(?, ?, ...)`; los valores siempre van con `.bind()`.
    let mut consulta =
        QueryBuilder::new("SELECT id, CONCAT(nombre, ' ', apellido) AS nombre_completo FROM usuarios WHERE id IN (");
    let mut separados = consulta.separated(", ");
    for id in ids {
        separados.push_bind(*id);
    }
    consulta.push(") ORDER BY id");
    let filas: Vec<(u64, String)> = consulta.build_query_as().fetch_all(conexion).await?;
    Ok(filas.into_iter().map(|(id, nombre_completo)| PersonaResumen { id, nombre_completo }).collect())
}

/// Bono de una planilla por su id (`None` si no existe o es de otra planilla).
pub async fn buscar_bono(
    conexion: &mut sqlx::MySqlConnection,
    planilla_id: u64,
    bono_id: u64,
) -> Result<Option<BonoFila>, ErrorApi> {
    let fila = sqlx::query_as::<_, BonoFila>(
        "SELECT id, persona_id, concepto, monto FROM bonos WHERE id = ? AND planilla_id = ?",
    )
    .bind(bono_id)
    .bind(planilla_id)
    .fetch_optional(conexion)
    .await?;
    Ok(fila)
}

/// Inserta un bono y devuelve su id.
pub async fn insertar_bono(
    conexion: &mut sqlx::MySqlConnection,
    planilla_id: u64,
    persona_id: u64,
    concepto: &str,
    monto: Decimal,
    creado_por: u64,
) -> Result<u64, ErrorApi> {
    let resultado = sqlx::query(
        "INSERT INTO bonos (planilla_id, persona_id, concepto, monto, creado_por, creado_en, actualizado_en) \
         VALUES (?, ?, ?, ?, ?, UTC_TIMESTAMP(3), UTC_TIMESTAMP(3))",
    )
    .bind(planilla_id)
    .bind(persona_id)
    .bind(concepto)
    .bind(monto)
    .bind(creado_por)
    .execute(conexion)
    .await?;
    Ok(resultado.last_insert_id())
}

/// Cambia el concepto y el monto de un bono.
pub async fn actualizar_bono(
    conexion: &mut sqlx::MySqlConnection,
    bono_id: u64,
    concepto: &str,
    monto: Decimal,
) -> Result<(), ErrorApi> {
    sqlx::query("UPDATE bonos SET concepto = ?, monto = ?, actualizado_en = UTC_TIMESTAMP(3) WHERE id = ?")
        .bind(concepto)
        .bind(monto)
        .bind(bono_id)
        .execute(conexion)
        .await?;
    Ok(())
}

/// Borra un bono por su id (ya leído antes: nunca un borrado que pueda no encontrar filas).
pub async fn borrar_bono(conexion: &mut sqlx::MySqlConnection, bono_id: u64) -> Result<(), ErrorApi> {
    borrar_por_id(conexion, "bonos", &[bono_id]).await
}

/// Inserta la planilla de una quincena en borrador y devuelve su id.
pub async fn insertar_quincena(
    conexion: &mut sqlx::MySqlConnection,
    q: Quincena,
    generada_por: u64,
) -> Result<u64, ErrorApi> {
    let mitad = match q.mitad {
        MitadMes::Primera => "primera",
        MitadMes::Segunda => "segunda",
    };
    let resultado = sqlx::query(
        "INSERT INTO planillas (tipo, anio, mes, mitad, inicio, fin, estado, generada_por, generada_en, recalculada_en) \
         VALUES ('quincena', ?, ?, ?, ?, ?, 'borrador', ?, UTC_TIMESTAMP(3), UTC_TIMESTAMP(3))",
    )
    .bind(q.anio)
    .bind(q.mes)
    .bind(mitad)
    .bind(q.inicio())
    .bind(q.fin())
    .bind(generada_por)
    .execute(conexion)
    .await?;
    Ok(resultado.last_insert_id())
}

/// Anota el momento del último recálculo.
pub async fn marcar_recalculada(conexion: &mut sqlx::MySqlConnection, planilla_id: u64) -> Result<(), ErrorApi> {
    sqlx::query("UPDATE planillas SET recalculada_en = UTC_TIMESTAMP(3) WHERE id = ?")
        .bind(planilla_id)
        .execute(conexion)
        .await?;
    Ok(())
}

/// Guarda un recibo con sus líneas y los orígenes de cada línea.
pub async fn guardar_recibo(
    conexion: &mut sqlx::MySqlConnection,
    planilla_id: u64,
    recibo: &NuevoRecibo,
) -> Result<(), ErrorApi> {
    let advertencias = serde_json::to_string(&recibo.advertencias)
        .map_err(|error| ErrorApi::Interno(anyhow::anyhow!("no se pudieron serializar las advertencias: {error}")))?;
    let persona = &recibo.persona;
    let totales = &recibo.totales;
    let recibo_id = sqlx::query(
        "INSERT INTO recibos (planilla_id, persona_id, nombre_completo, cedula, departamento, fecha_ingreso, \
         salario_mensual, tipo_jornada, dias_pagables, total_ingresos, total_descuentos, base_gravable, css, \
         seguro_educativo, isr, neto, advertencias) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(planilla_id)
    .bind(persona.id)
    .bind(&persona.nombre_completo)
    .bind(&persona.cedula)
    .bind(&persona.departamento_nombre)
    .bind(persona.fecha_ingreso)
    .bind(persona.salario_mensual)
    .bind(&recibo.tipo_jornada)
    .bind(recibo.dias_pagables)
    .bind(totales.total_ingresos)
    .bind(totales.total_descuentos)
    .bind(totales.base_gravable)
    .bind(totales.css)
    .bind(totales.seguro_educativo)
    .bind(totales.isr)
    .bind(totales.neto)
    .bind(advertencias)
    .execute(&mut *conexion)
    .await?
    .last_insert_id();
    for (orden, nueva) in recibo.lineas.iter().enumerate() {
        let linea = &nueva.linea;
        let detalle = linea.detalle.as_ref().map(ToString::to_string);
        let linea_id = sqlx::query(
            "INSERT INTO lineas_recibo (recibo_id, orden, clase, tipo, concepto, cantidad, monto, quincena_origen, detalle) \
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(recibo_id)
        .bind(orden as u16)
        .bind(super::modelo::codigo_de_clase(linea.clase)?)
        .bind(codigo_de_tipo(linea.tipo))
        .bind(&linea.concepto)
        .bind(linea.cantidad)
        .bind(linea.monto)
        .bind(&nueva.quincena_origen)
        .bind(detalle)
        .execute(&mut *conexion)
        .await?
        .last_insert_id();
        if nueva.origenes.is_empty() {
            continue;
        }
        // Solo se arma la lista de marcadores `(?, ?, ...)`; los valores siempre van con `.bind()`.
        let mut consulta =
            QueryBuilder::new("INSERT INTO origenes_linea (linea_id, tipo_registro, registro_id, fecha, con_efecto) ");
        consulta.push_values(&nueva.origenes, |mut fila, origen| {
            fila.push_bind(linea_id)
                .push_bind(origen.tipo_registro.codigo())
                .push_bind(origen.registro_id)
                .push_bind(origen.fecha)
                .push_bind(origen.con_efecto);
        });
        consulta.build().execute(&mut *conexion).await?;
    }
    Ok(())
}

/// Código del tipo de línea en la base.
fn codigo_de_tipo(tipo: super::calculo::TipoLinea) -> &'static str {
    match tipo {
        super::calculo::TipoLinea::Ingreso => "ingreso",
        super::calculo::TipoLinea::Descuento => "descuento",
        super::calculo::TipoLinea::Deduccion => "deduccion",
    }
}

/// Arma `SELECT id FROM <tabla> WHERE <columna> IN (...)` y devuelve los id; sin valores no consulta nada.
async fn ids_donde_en(
    conexion: &mut sqlx::MySqlConnection,
    tabla: &str,
    columna: &str,
    valores: &[u64],
) -> Result<Vec<u64>, ErrorApi> {
    if valores.is_empty() {
        return Ok(Vec::new());
    }
    // `tabla` y `columna` son constantes del código; los valores siempre van con `.bind()`.
    let mut consulta = QueryBuilder::new(format!("SELECT id FROM {tabla} WHERE {columna} IN ("));
    let mut separados = consulta.separated(", ");
    for valor in valores {
        separados.push_bind(*valor);
    }
    consulta.push(")");
    let filas: Vec<(u64,)> = consulta.build_query_as().fetch_all(conexion).await?;
    Ok(filas.into_iter().map(|(id,)| id).collect())
}

/// Borra las filas de `tabla` con esos id; sin id no hace nada (un borrado vacío tomaría un gap lock).
async fn borrar_por_id(conexion: &mut sqlx::MySqlConnection, tabla: &str, ids: &[u64]) -> Result<(), ErrorApi> {
    if ids.is_empty() {
        return Ok(());
    }
    // `tabla` es una constante del código; los id siempre van con `.bind()`.
    let mut consulta = QueryBuilder::new(format!("DELETE FROM {tabla} WHERE id IN ("));
    let mut separados = consulta.separated(", ");
    for id in ids {
        separados.push_bind(*id);
    }
    consulta.push(")");
    consulta.build().execute(conexion).await?;
    Ok(())
}

/// Borra los recibos de un borrador con sus líneas y orígenes (los bonos se conservan). Todo por los id leídos antes.
pub async fn borrar_recibos_de_planilla(
    conexion: &mut sqlx::MySqlConnection,
    planilla_id: u64,
) -> Result<(), ErrorApi> {
    let recibos: Vec<(u64,)> = sqlx::query_as("SELECT id FROM recibos WHERE planilla_id = ?")
        .bind(planilla_id)
        .fetch_all(&mut *conexion)
        .await?;
    let recibos: Vec<u64> = recibos.into_iter().map(|(id,)| id).collect();
    let lineas = ids_donde_en(conexion, "lineas_recibo", "recibo_id", &recibos).await?;
    let origenes = ids_donde_en(conexion, "origenes_linea", "linea_id", &lineas).await?;
    borrar_por_id(conexion, "origenes_linea", &origenes).await?;
    borrar_por_id(conexion, "lineas_recibo", &lineas).await?;
    borrar_por_id(conexion, "recibos", &recibos).await?;
    Ok(())
}

/// Bonos de la planilla agrupados por persona, en el orden en que se cargaron.
pub async fn bonos_por_persona(
    conexion: &mut sqlx::MySqlConnection,
    planilla_id: u64,
) -> Result<HashMap<u64, Vec<BonoCalculo>>, ErrorApi> {
    let filas = bonos_de_planilla(conexion, planilla_id).await?;
    let mut por_persona: HashMap<u64, Vec<BonoCalculo>> = HashMap::new();
    for bono in filas {
        por_persona
            .entry(bono.persona_id)
            .or_default()
            .push(BonoCalculo { concepto: bono.concepto, monto: bono.monto });
    }
    Ok(por_persona)
}

/// Bonos de la planilla, en el orden en que se cargaron.
pub async fn bonos_de_planilla(
    conexion: &mut sqlx::MySqlConnection,
    planilla_id: u64,
) -> Result<Vec<BonoFila>, ErrorApi> {
    let filas = sqlx::query_as::<_, BonoFila>(
        "SELECT id, persona_id, concepto, monto FROM bonos WHERE planilla_id = ? ORDER BY id",
    )
    .bind(planilla_id)
    .fetch_all(conexion)
    .await?;
    Ok(filas)
}

/// Consulta base de un recibo (las advertencias JSON se leen como texto).
const SELECCION_RECIBO: &str = "SELECT id, persona_id, nombre_completo, cedula, departamento, fecha_ingreso, \
    salario_mensual, tipo_jornada, dias_pagables, total_ingresos, total_descuentos, base_gravable, css, \
    seguro_educativo, isr, neto, saldo_vacaciones, CAST(advertencias AS CHAR) AS advertencias FROM recibos";

/// Recibos de la planilla ordenados por nombre.
pub async fn recibos_de_planilla(
    conexion: &mut sqlx::MySqlConnection,
    planilla_id: u64,
) -> Result<Vec<ReciboFila>, ErrorApi> {
    let filas = sqlx::query_as::<_, ReciboFila>(&format!(
        "{SELECCION_RECIBO} WHERE planilla_id = ? ORDER BY nombre_completo, id"
    ))
    .bind(planilla_id)
    .fetch_all(conexion)
    .await?;
    Ok(filas)
}

/// Recibo de una persona en la planilla.
pub async fn recibo_de_persona(
    conexion: &mut sqlx::MySqlConnection,
    planilla_id: u64,
    persona_id: u64,
) -> Result<Option<ReciboFila>, ErrorApi> {
    let fila = sqlx::query_as::<_, ReciboFila>(&format!("{SELECCION_RECIBO} WHERE planilla_id = ? AND persona_id = ?"))
        .bind(planilla_id)
        .bind(persona_id)
        .fetch_optional(conexion)
        .await?;
    Ok(fila)
}

/// Líneas de un conjunto de recibos, en su orden.
pub async fn lineas_de_recibos(
    conexion: &mut sqlx::MySqlConnection,
    recibos: &[u64],
) -> Result<Vec<LineaFila>, ErrorApi> {
    if recibos.is_empty() {
        return Ok(Vec::new());
    }
    // Solo se arma la lista de marcadores `(?, ?, ...)`; los valores siempre van con `.bind()`.
    let mut consulta = QueryBuilder::new(
        "SELECT id, recibo_id, clase, tipo, concepto, cantidad, monto, quincena_origen, CAST(detalle AS CHAR) AS detalle \
         FROM lineas_recibo WHERE recibo_id IN (",
    );
    let mut separados = consulta.separated(", ");
    for id in recibos {
        separados.push_bind(*id);
    }
    consulta.push(") ORDER BY recibo_id, orden");
    Ok(consulta.build_query_as::<LineaFila>().fetch_all(conexion).await?)
}

/// Orígenes de un conjunto de líneas, por fecha.
pub async fn origenes_de_lineas(
    conexion: &mut sqlx::MySqlConnection,
    lineas: &[u64],
) -> Result<Vec<OrigenFila>, ErrorApi> {
    if lineas.is_empty() {
        return Ok(Vec::new());
    }
    // Solo se arma la lista de marcadores `(?, ?, ...)`; los valores siempre van con `.bind()`.
    let mut consulta = QueryBuilder::new(
        "SELECT linea_id, tipo_registro, registro_id, fecha, con_efecto FROM origenes_linea WHERE linea_id IN (",
    );
    let mut separados = consulta.separated(", ");
    for id in lineas {
        separados.push_bind(*id);
    }
    consulta.push(") ORDER BY linea_id, fecha, id");
    Ok(consulta.build_query_as::<OrigenFila>().fetch_all(conexion).await?)
}

// ---------------------------------------------------------------------------
// Lecturas de los registros ya decididos (solo aprobado, confirmado o validado)
// ---------------------------------------------------------------------------

/// Solicitud aprobada que toca la quincena.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct SolicitudAprobada {
    pub id: u64,
    pub tipo: String,
    pub fecha_inicio: NaiveDate,
    pub fecha_fin: NaiveDate,
    pub hora_inicio: Option<NaiveTime>,
    pub hora_fin: Option<NaiveTime>,
    pub con_goce: Option<bool>,
}

/// Solicitudes aprobadas de la persona cuyo rango toca `desde`..`hasta`.
pub async fn solicitudes_aprobadas_entre(
    conexion: &mut sqlx::MySqlConnection,
    persona_id: u64,
    desde: NaiveDate,
    hasta: NaiveDate,
) -> Result<Vec<SolicitudAprobada>, ErrorApi> {
    let filas = sqlx::query_as::<_, SolicitudAprobada>(
        "SELECT id, tipo, fecha_inicio, fecha_fin, hora_inicio, hora_fin, con_goce FROM solicitudes \
         WHERE solicitante_id = ? AND estado = 'aprobada' AND fecha_inicio <= ? AND fecha_fin >= ? ORDER BY fecha_inicio, id",
    )
    .bind(persona_id)
    .bind(hasta)
    .bind(desde)
    .fetch_all(conexion)
    .await?;
    Ok(filas)
}

/// Días de ausencia injustificada de la persona en el rango: (id de la incidencia, fecha).
pub async fn ausencias_injustificadas_entre(
    conexion: &mut sqlx::MySqlConnection,
    persona_id: u64,
    desde: NaiveDate,
    hasta: NaiveDate,
) -> Result<Vec<(u64, NaiveDate)>, ErrorApi> {
    let filas = sqlx::query_as(
        "SELECT i.id, d.fecha FROM dias_incidencia d JOIN incidencias i ON i.id = d.incidencia_id \
         WHERE d.persona_id = ? AND i.tipo = 'ausencia' AND i.estado = 'injustificada' AND d.fecha BETWEEN ? AND ? \
         ORDER BY d.fecha, i.id",
    )
    .bind(persona_id)
    .bind(desde)
    .bind(hasta)
    .fetch_all(conexion)
    .await?;
    Ok(filas)
}

/// Tardanzas injustificadas de la persona en el rango: (id, fecha, minutos).
pub async fn tardanzas_injustificadas_entre(
    conexion: &mut sqlx::MySqlConnection,
    persona_id: u64,
    desde: NaiveDate,
    hasta: NaiveDate,
) -> Result<Vec<(u64, NaiveDate, Option<u16>)>, ErrorApi> {
    let filas = sqlx::query_as(
        "SELECT id, fecha_inicio, minutos FROM incidencias \
         WHERE persona_id = ? AND tipo = 'tardanza' AND estado = 'injustificada' AND fecha_inicio BETWEEN ? AND ? \
         ORDER BY fecha_inicio, id",
    )
    .bind(persona_id)
    .bind(desde)
    .bind(hasta)
    .fetch_all(conexion)
    .await?;
    Ok(filas)
}

/// Tramo congelado de horas extra confirmadas.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct TramoConfirmado {
    pub id: u64,
    pub fecha: NaiveDate,
    pub horas: Decimal,
    pub factor_total: Decimal,
}

/// Tramos de horas extra confirmadas de la persona con fecha en el rango.
pub async fn tramos_confirmados_entre(
    conexion: &mut sqlx::MySqlConnection,
    persona_id: u64,
    desde: NaiveDate,
    hasta: NaiveDate,
) -> Result<Vec<TramoConfirmado>, ErrorApi> {
    let filas = sqlx::query_as::<_, TramoConfirmado>(
        "SELECT t.id, t.fecha, t.horas, t.factor_total FROM tramos_horas_extra t \
         JOIN horas_extra h ON h.id = t.horas_extra_id \
         WHERE h.persona_id = ? AND h.estado = 'confirmada' AND t.fecha BETWEEN ? AND ? ORDER BY t.fecha, t.id",
    )
    .bind(persona_id)
    .bind(desde)
    .bind(hasta)
    .fetch_all(conexion)
    .await?;
    Ok(filas)
}
