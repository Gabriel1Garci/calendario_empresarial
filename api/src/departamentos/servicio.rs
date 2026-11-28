//! Patrón Capa de servicio: aquí viven las reglas de los departamentos (validaciones, transacciones y auditoría).
//! Las rutas llaman a este módulo y este módulo llama al repositorio y a las reglas puras.

use chrono::{NaiveTime, Weekday};
use serde_json::{json, Map, Value};

use crate::auditoria::{self, EventoAuditoria};
use crate::departamentos::modelo::{
    CambiosDepartamento, Departamento, DepartamentoPublico, HorarioBaseFila, HorarioBasePublico, NuevoDepartamento,
    NuevoHorario, NuevosLimites, SupervisorResumen,
};
use crate::departamentos::reglas::{
    dias_a_codigos, dias_a_texto, dias_desde_codigos, dias_desde_texto, hora_a_texto, hora_desde_texto,
    validar_baja_de_limites, validar_horario_base, validar_limites,
};
use crate::departamentos::repo;
use crate::error::ErrorApi;
use crate::estado::EstadoApp;
use crate::fechas::hoy_en_panama;
use crate::horas_extra::horas_efectivas;
use crate::roles::Rol;
use crate::usuarios;

/// Horario con el que nace todo departamento: lunes a viernes, 08:00 a 17:00, una hora de almuerzo.
const DIAS_POR_DEFECTO: [Weekday; 5] = [Weekday::Mon, Weekday::Tue, Weekday::Wed, Weekday::Thu, Weekday::Fri];
const ENTRADA_POR_DEFECTO: (u32, u32) = (8, 0);
const SALIDA_POR_DEFECTO: (u32, u32) = (17, 0);
const ALMUERZO_POR_DEFECTO_MINUTOS: u32 = 60;

/// Nombre del departamento: 1 a 80 caracteres tras `trim`; devuelve el nombre ya recortado.
fn validar_nombre(nombre: &str) -> Result<String, ErrorApi> {
    let recortado = nombre.trim();
    let largo = recortado.chars().count();
    if largo == 0 || largo > 80 {
        return Err(ErrorApi::Validacion {
            codigo: "nombre_invalido",
            mensaje: "El nombre debe tener entre 1 y 80 caracteres.".into(),
        });
    }
    Ok(recortado.to_string())
}

/// Convierte la fila del horario en lo que ve el cliente; si lo guardado no cumple las reglas es un error interno.
fn horario_publico(fila: &HorarioBaseFila) -> Result<HorarioBasePublico, ErrorApi> {
    let dias = dias_desde_texto(&fila.dias_laborables);
    let almuerzo = u32::from(fila.almuerzo_minutos);
    let tipo = validar_horario_base(&dias, fila.hora_entrada, fila.hora_salida, almuerzo).map_err(|error| {
        ErrorApi::Interno(anyhow::anyhow!("horario guardado inválido en el departamento {}: {error}", fila.departamento_id))
    })?;
    Ok(HorarioBasePublico {
        dias_laborables: dias_a_codigos(&dias),
        hora_entrada: hora_a_texto(fila.hora_entrada),
        hora_salida: hora_a_texto(fila.hora_salida),
        almuerzo_minutos: almuerzo,
        tipo_jornada: tipo.codigo().to_string(),
        horas_efectivas: horas_efectivas(fila.hora_entrada, fila.hora_salida, almuerzo),
        vigente_desde: fila.vigente_desde,
    })
}

/// Arma el departamento para el cliente: su horario de hoy, su supervisor y cuántas personas activas tiene.
async fn armar_publico(
    conexion: &mut sqlx::MySqlConnection,
    departamento: Departamento,
) -> Result<DepartamentoPublico, ErrorApi> {
    // Todo departamento nace con su horario; que falte es una inconsistencia, no un "no encontrado".
    let horario = repo::horario_vigente(&mut *conexion, departamento.id, hoy_en_panama()).await?.ok_or_else(|| {
        ErrorApi::Interno(anyhow::anyhow!("el departamento {} no tiene horario vigente", departamento.id))
    })?;
    let supervisor = match departamento.supervisor_id {
        Some(usuario_id) => repo::resumen_de_supervisor(&mut *conexion, usuario_id).await?,
        None => None,
    };
    let cantidad_personas = repo::contar_personas_activas(&mut *conexion, departamento.id).await?;
    Ok(DepartamentoPublico {
        id: departamento.id,
        nombre: departamento.nombre,
        supervisor,
        limite_por_dia: departamento.limite_por_dia,
        limite_por_hora: departamento.limite_por_hora,
        horario: horario_publico(&horario)?,
        cantidad_personas,
    })
}

/// Compara dos JSON objeto y devuelve (valores anteriores, valores nuevos) solo de las claves que difieren.
fn diferencias(anterior: &Value, nuevo: &Value) -> (Map<String, Value>, Map<String, Value>) {
    let (mut antes, mut despues) = (Map::new(), Map::new());
    if let (Some(viejo), Some(actual)) = (anterior.as_object(), nuevo.as_object()) {
        for (clave, valor_nuevo) in actual {
            let valor_viejo = viejo.get(clave).unwrap_or(&Value::Null);
            if valor_viejo != valor_nuevo {
                antes.insert(clave.clone(), valor_viejo.clone());
                despues.insert(clave.clone(), valor_nuevo.clone());
            }
        }
    }
    (antes, despues)
}

/// Registra un evento de auditoría sobre un departamento, hecho por el usuario `actor_id`, dentro de la transacción.
async fn registrar_evento(
    conexion: &mut sqlx::MySqlConnection,
    actor_id: u64,
    ip: Option<String>,
    accion: &str,
    departamento_id: u64,
    valor_anterior: Option<Value>,
    valor_nuevo: Option<Value>,
) -> Result<(), ErrorApi> {
    auditoria::registrar(
        conexion,
        EventoAuditoria {
            usuario_id: Some(actor_id),
            en_nombre_de: None,
            accion,
            entidad: "departamento",
            entidad_id: Some(departamento_id.to_string()),
            valor_anterior,
            valor_nuevo,
            ip,
        },
    )
    .await
}

/// Audita solo los campos que cambiaron entre `antes` y `despues`; si no cambió nada, no registra nada.
async fn auditar_cambios(
    conexion: &mut sqlx::MySqlConnection,
    actor_id: u64,
    ip: Option<String>,
    accion: &str,
    departamento_id: u64,
    antes: &Value,
    despues: &Value,
) -> Result<(), ErrorApi> {
    let (valores_antes, valores_despues) = diferencias(antes, despues);
    if valores_antes.is_empty() {
        return Ok(());
    }
    let (anterior, nuevo) = (Some(Value::Object(valores_antes)), Some(Value::Object(valores_despues)));
    registrar_evento(conexion, actor_id, ip, accion, departamento_id, anterior, nuevo).await
}

/// Lista los departamentos ordenados por nombre, cada uno con su horario, supervisor y cantidad de personas.
pub async fn listar(estado: &EstadoApp) -> Result<Vec<DepartamentoPublico>, ErrorApi> {
    let mut conexion = estado.pool.acquire().await?;
    let mut publicos = Vec::new();
    for departamento in repo::listar(&mut *conexion).await? {
        publicos.push(armar_publico(&mut conexion, departamento).await?);
    }
    Ok(publicos)
}

/// Crea el departamento con cupos 1/1 y el horario por defecto vigente desde hoy; audita `departamento_creado`.
pub async fn crear(
    estado: &EstadoApp,
    actor_id: u64,
    ip: Option<String>,
    nuevo: NuevoDepartamento,
) -> Result<DepartamentoPublico, ErrorApi> {
    let nombre = validar_nombre(&nuevo.nombre)?;
    let mut transaccion = estado.pool.begin().await?;
    let id = repo::insertar(&mut *transaccion, &nombre).await?;
    let entrada = NaiveTime::from_hms_opt(ENTRADA_POR_DEFECTO.0, ENTRADA_POR_DEFECTO.1, 0).expect("hora válida");
    let salida = NaiveTime::from_hms_opt(SALIDA_POR_DEFECTO.0, SALIDA_POR_DEFECTO.1, 0).expect("hora válida");
    let dias = dias_a_texto(&DIAS_POR_DEFECTO);
    repo::guardar_horario(&mut *transaccion, id, hoy_en_panama(), &dias, entrada, salida, ALMUERZO_POR_DEFECTO_MINUTOS)
        .await?;
    let departamento = repo::buscar_por_id(&mut *transaccion, id).await?.ok_or(ErrorApi::NoEncontrado)?;
    let creado = armar_publico(&mut transaccion, departamento).await?;
    let valor_nuevo = serde_json::to_value(&creado).unwrap_or(Value::Null);
    registrar_evento(&mut transaccion, actor_id, ip, "departamento_creado", id, None, Some(valor_nuevo)).await?;
    transaccion.commit().await?;
    Ok(creado)
}

/// Comprueba que la persona pueda supervisar el departamento `departamento_id`: activa, con rol supervisor y de ese departamento.
fn validar_supervisor(supervisor: Option<&usuarios::modelo::Usuario>, departamento_id: u64) -> Result<(), ErrorApi> {
    let Some(supervisor) = supervisor.filter(|persona| persona.activo) else {
        return Err(ErrorApi::Validacion {
            codigo: "supervisor_invalido",
            mensaje: "El supervisor elegido no existe o está inactivo.".into(),
        });
    };
    if supervisor.rol != Rol::Supervisor {
        return Err(ErrorApi::Validacion {
            codigo: "no_es_supervisor",
            mensaje: "La persona elegida no tiene el rol de supervisor.".into(),
        });
    }
    if supervisor.departamento_id != Some(departamento_id) {
        return Err(ErrorApi::Conflicto {
            codigo: "supervisor_de_otro_departamento",
            mensaje: "Primero asigna a esta persona al departamento.".into(),
        });
    }
    Ok(())
}

/// Cambia el nombre y el supervisor (`None` = sin supervisor); audita `departamento_editado` con lo que cambió.
pub async fn editar(
    estado: &EstadoApp,
    actor_id: u64,
    ip: Option<String>,
    id: u64,
    cambios: CambiosDepartamento,
) -> Result<DepartamentoPublico, ErrorApi> {
    let nombre = validar_nombre(&cambios.nombre)?;
    let mut transaccion = estado.pool.begin().await?;
    // Orden de bloqueos fijo: primero la fila del usuario elegido como supervisor y después la del departamento
    // (igual que `exigir_otro_admin` en usuarios/servicio.rs): así dos peticiones simultáneas se turnan
    // en vez de esperarse en círculo (deadlock).
    let supervisor = match cambios.supervisor_id {
        Some(usuario_id) => usuarios::repo::buscar_por_id_para_actualizar(&mut transaccion, usuario_id).await?,
        None => None,
    };
    let actual = repo::buscar_por_id_para_actualizar(&mut transaccion, id).await?.ok_or(ErrorApi::NoEncontrado)?;
    if cambios.supervisor_id.is_some() {
        validar_supervisor(supervisor.as_ref(), id)?;
    }
    repo::actualizar_nombre_y_supervisor(&mut *transaccion, id, &nombre, cambios.supervisor_id).await?;
    let antes = json!({"nombre": actual.nombre, "supervisor_id": actual.supervisor_id});
    let despues = json!({"nombre": nombre, "supervisor_id": cambios.supervisor_id});
    auditar_cambios(&mut transaccion, actor_id, ip, "departamento_editado", id, &antes, &despues).await?;
    let guardado = repo::buscar_por_id(&mut *transaccion, id).await?.ok_or(ErrorApi::NoEncontrado)?;
    let publico = armar_publico(&mut transaccion, guardado).await?;
    transaccion.commit().await?;
    Ok(publico)
}

/// Cambia los cupos de ausencia; no deja bajarlos por debajo de lo ya aprobado; audita `limites_cambiados`.
pub async fn cambiar_limites(
    estado: &EstadoApp,
    actor_id: u64,
    ip: Option<String>,
    id: u64,
    limites: NuevosLimites,
) -> Result<DepartamentoPublico, ErrorApi> {
    validar_limites(limites.limite_por_dia, limites.limite_por_hora)?;
    let mut transaccion = estado.pool.begin().await?;
    let actual = repo::buscar_por_id_para_actualizar(&mut transaccion, id).await?.ok_or(ErrorApi::NoEncontrado)?;
    let (dias, franjas) = repo::ocupacion_aprobada_futura(&mut transaccion, id, hoy_en_panama()).await?;
    validar_baja_de_limites(limites.limite_por_dia, limites.limite_por_hora, &dias, &franjas)?;
    repo::actualizar_limites(&mut *transaccion, id, limites.limite_por_dia, limites.limite_por_hora).await?;
    let antes = json!({"limite_por_dia": actual.limite_por_dia, "limite_por_hora": actual.limite_por_hora});
    let despues = json!({"limite_por_dia": limites.limite_por_dia, "limite_por_hora": limites.limite_por_hora});
    auditar_cambios(&mut transaccion, actor_id, ip, "limites_cambiados", id, &antes, &despues).await?;
    let guardado = repo::buscar_por_id(&mut *transaccion, id).await?.ok_or(ErrorApi::NoEncontrado)?;
    let publico = armar_publico(&mut transaccion, guardado).await?;
    transaccion.commit().await?;
    Ok(publico)
}

/// Campos del horario que se auditan (sin la fecha de vigencia ni los datos derivados).
fn horario_a_json(fila: &HorarioBaseFila) -> Value {
    json!({
        "dias_laborables": dias_a_codigos(&dias_desde_texto(&fila.dias_laborables)),
        "hora_entrada": hora_a_texto(fila.hora_entrada),
        "hora_salida": hora_a_texto(fila.hora_salida),
        "almuerzo_minutos": fila.almuerzo_minutos,
    })
}

/// Cambia el horario base desde hoy (reemplaza el de hoy si ya había uno); audita `horario_cambiado`.
pub async fn cambiar_horario(
    estado: &EstadoApp,
    actor_id: u64,
    ip: Option<String>,
    id: u64,
    horario: NuevoHorario,
) -> Result<DepartamentoPublico, ErrorApi> {
    let dias = dias_desde_codigos(&horario.dias_laborables)?;
    let entrada = hora_desde_texto(&horario.hora_entrada)?;
    let salida = hora_desde_texto(&horario.hora_salida)?;
    validar_horario_base(&dias, entrada, salida, horario.almuerzo_minutos)?;

    let hoy = hoy_en_panama();
    let mut transaccion = estado.pool.begin().await?;
    let actual = repo::buscar_por_id_para_actualizar(&mut transaccion, id).await?.ok_or(ErrorApi::NoEncontrado)?;
    let vigente = repo::horario_vigente(&mut *transaccion, id, hoy).await?.ok_or_else(|| {
        ErrorApi::Interno(anyhow::anyhow!("el departamento {id} no tiene horario vigente"))
    })?;
    repo::guardar_horario(&mut *transaccion, id, hoy, &dias_a_texto(&dias), entrada, salida, horario.almuerzo_minutos)
        .await?;
    let nuevo = repo::horario_vigente(&mut *transaccion, id, hoy).await?.ok_or_else(|| {
        ErrorApi::Interno(anyhow::anyhow!("el departamento {id} perdió su horario vigente"))
    })?;
    auditar_cambios(&mut transaccion, actor_id, ip, "horario_cambiado", id, &horario_a_json(&vigente), &horario_a_json(&nuevo))
        .await?;
    let publico = armar_publico(&mut transaccion, actual).await?;
    transaccion.commit().await?;
    Ok(publico)
}

/// Supervisores activos del departamento que se pueden elegir como su supervisor.
pub async fn candidatos_supervisor(estado: &EstadoApp, id: u64) -> Result<Vec<SupervisorResumen>, ErrorApi> {
    repo::buscar_por_id(&estado.pool, id).await?.ok_or(ErrorApi::NoEncontrado)?;
    repo::candidatos_a_supervisor(&estado.pool, id).await
}
