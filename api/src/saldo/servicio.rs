//! Patrón Capa de servicio: reglas del saldo de vacaciones (quién es empleado, ajustes auditados, datos laborales).
//! Las rutas llaman aquí y este módulo llama al repositorio. El saldo no se guarda: se calcula en cada consulta.

use std::collections::HashMap;

use serde_json::json;
use sqlx::MySqlConnection;

use crate::auditoria::{self, EventoAuditoria};
use crate::error::ErrorApi;
use crate::estado::EstadoApp;
use crate::fechas::hoy_en_panama;
use crate::roles::Rol;
use crate::saldo::modelo::{
    AjustePublico, ConsultaEmpleados, DatosDeSaldo, DatosLaborales, DepartamentoDeEmpleado, DetalleEmpleado,
    DetalleSaldo, EmpleadoFila, EmpleadoPublico, NuevoAjuste, PaginaEmpleados, SaldoPublico,
};
use crate::saldo::reglas::{calcular_saldo, redondear, validar_dias_de_ajuste, Saldo};
use crate::saldo::repo;
use crate::usuarios;
use crate::usuarios::modelo::{Actor, CambiosUsuario};
use crate::validacion::{validar_fecha_ingreso, validar_texto};

/// Máximo de caracteres del texto de búsqueda de empleados.
const MAXIMO_BUSQUEDA: usize = 80;
/// Máximo de caracteres del motivo de un ajuste.
const MAXIMO_MOTIVO: usize = 300;

/// Aplica la fórmula del saldo a los datos leídos de la base, con la fecha de hoy en Panamá.
pub fn saldo_calculado(datos: &DatosDeSaldo) -> Saldo {
    calcular_saldo(datos.fecha_ingreso, hoy_en_panama(), datos.tomados, datos.en_tramite, datos.ajustes)
}

/// Saldo actual de una persona (lo reutilizan las bandejas de solicitudes). 404 si la persona no existe.
pub async fn saldo_de(conexion: &mut MySqlConnection, usuario_id: u64) -> Result<Saldo, ErrorApi> {
    let datos = repo::saldos_de(conexion, &[usuario_id]).await?;
    datos.get(&usuario_id).map(saldo_calculado).ok_or(ErrorApi::NoEncontrado)
}

/// Mi saldo: el de la persona de la sesión, con la fecha de ingreso y el historial de ajustes.
pub async fn mi_saldo(estado: &EstadoApp, usuario_id: u64) -> Result<DetalleSaldo, ErrorApi> {
    let mut conexion = estado.pool.acquire().await?;
    let datos = repo::saldos_de(&mut conexion, &[usuario_id]).await?;
    let datos = datos.get(&usuario_id).ok_or(ErrorApi::NoEncontrado)?;
    let ajustes = repo::ajustes_de(&mut conexion, usuario_id).await?;
    Ok(DetalleSaldo {
        fecha_ingreso: datos.fecha_ingreso,
        saldo: SaldoPublico::from(&saldo_calculado(datos)),
        ajustes: ajustes.into_iter().map(AjustePublico::from).collect(),
    })
}

/// Une cada fila de empleado con su saldo (ya consultado en bloque).
fn armar_empleado(fila: EmpleadoFila, saldos: &HashMap<u64, DatosDeSaldo>) -> Result<EmpleadoPublico, ErrorApi> {
    let datos = saldos
        .get(&fila.id)
        .ok_or_else(|| ErrorApi::Interno(anyhow::anyhow!("sin datos de saldo para el empleado {}", fila.id)))?;
    let departamento = match (fila.departamento_id, fila.departamento_nombre) {
        (Some(id), Some(nombre)) => Some(DepartamentoDeEmpleado { id, nombre }),
        _ => None,
    };
    Ok(EmpleadoPublico {
        id: fila.id,
        nombre_completo: fila.nombre_completo,
        cedula: fila.cedula,
        rol: fila.rol,
        departamento,
        fecha_ingreso: fila.fecha_ingreso,
        salario_mensual: fila.salario_mensual,
        saldo: SaldoPublico::from(&saldo_calculado(datos)),
    })
}

/// Lista empleados paginados (con búsqueda opcional); los saldos de la página se piden en una sola consulta.
pub async fn listar_empleados(estado: &EstadoApp, consulta: ConsultaEmpleados) -> Result<PaginaEmpleados, ErrorApi> {
    let (pagina, por_pagina) = usuarios::servicio::validar_paginacion(consulta.pagina, consulta.por_pagina)?;
    let buscar = consulta.buscar.as_deref().map(str::trim).unwrap_or("");
    if buscar.chars().count() > MAXIMO_BUSQUEDA {
        return Err(ErrorApi::Validacion {
            codigo: "busqueda_invalida",
            mensaje: "La búsqueda admite hasta 80 caracteres.".into(),
        });
    }
    let mut conexion = estado.pool.acquire().await?;
    let total = repo::contar_empleados(&mut conexion, buscar).await?;
    let total_paginas = if total == 0 { 1 } else { total.div_ceil(por_pagina) };
    let desplazamiento = (pagina - 1).saturating_mul(por_pagina);
    let filas = repo::listar_empleados(&mut conexion, buscar, por_pagina, desplazamiento).await?;
    let ids: Vec<u64> = filas.iter().map(|fila| fila.id).collect();
    let saldos = repo::saldos_de(&mut conexion, &ids).await?;
    let empleados = filas.into_iter().map(|fila| armar_empleado(fila, &saldos)).collect::<Result<Vec<_>, _>>()?;
    Ok(PaginaEmpleados { empleados, pagina, por_pagina, total, total_paginas })
}

/// Un empleado con su saldo y su historial de ajustes. 404 si no es empleado (gerencia, admin, inactivo, inexistente).
pub async fn detalle_empleado(estado: &EstadoApp, id: u64) -> Result<DetalleEmpleado, ErrorApi> {
    let mut conexion = estado.pool.acquire().await?;
    leer_detalle(&mut conexion, id).await
}

/// Lee el empleado, su saldo y sus ajustes con la conexión recibida.
async fn leer_detalle(conexion: &mut MySqlConnection, id: u64) -> Result<DetalleEmpleado, ErrorApi> {
    let fila = repo::empleado_por_id(conexion, id).await?.ok_or(ErrorApi::NoEncontrado)?;
    let saldos = repo::saldos_de(conexion, &[id]).await?;
    let ajustes = repo::ajustes_de(conexion, id).await?;
    Ok(DetalleEmpleado {
        empleado: armar_empleado(fila, &saldos)?,
        ajustes: ajustes.into_iter().map(AjustePublico::from).collect(),
    })
}

/// Bloquea al empleado (`FOR UPDATE`) y al actor (compartido) siempre en orden de id ascendente, para que dos
/// personas de RRHH que se ajustan entre sí a la vez no se esperen en círculo (deadlock).
/// Si el actor es el propio empleado, basta el bloqueo de escritura.
async fn bloquear_en_orden(conexion: &mut MySqlConnection, actor_id: u64, empleado_id: u64) -> Result<(), ErrorApi> {
    if actor_id == empleado_id {
        usuarios::repo::buscar_por_id_para_actualizar(conexion, empleado_id).await?.ok_or(ErrorApi::NoEncontrado)?;
    } else if actor_id < empleado_id {
        usuarios::repo::bloquear_para_lectura(conexion, actor_id).await?;
        usuarios::repo::buscar_por_id_para_actualizar(conexion, empleado_id).await?.ok_or(ErrorApi::NoEncontrado)?;
    } else {
        usuarios::repo::buscar_por_id_para_actualizar(conexion, empleado_id).await?.ok_or(ErrorApi::NoEncontrado)?;
        usuarios::repo::bloquear_para_lectura(conexion, actor_id).await?;
    }
    Ok(())
}

/// RRHH agrega un ajuste al saldo de un empleado (motivo obligatorio) y se audita `saldo_ajustado`.
pub async fn ajustar(
    estado: &EstadoApp,
    actor_id: u64,
    ip: Option<String>,
    empleado_id: u64,
    nuevo: NuevoAjuste,
) -> Result<DetalleEmpleado, ErrorApi> {
    let dias = validar_dias_de_ajuste(nuevo.dias)?;
    let motivo = validar_texto(&nuevo.motivo, MAXIMO_MOTIVO, "motivo_invalido", "El motivo es obligatorio y admite hasta 300 caracteres.")?;
    let mut transaccion = estado.pool.begin().await?;
    bloquear_en_orden(&mut transaccion, actor_id, empleado_id).await?;
    // Tras el bloqueo: si no es empleado (gerencia, admin, inactivo) es 404 y no se guarda nada.
    repo::empleado_por_id(&mut transaccion, empleado_id).await?.ok_or(ErrorApi::NoEncontrado)?;
    let antes = saldo_de(&mut transaccion, empleado_id).await?.disponibles;
    repo::insertar_ajuste(&mut transaccion, empleado_id, dias, &motivo, actor_id).await?;
    auditoria::registrar(
        &mut *transaccion,
        EventoAuditoria {
            usuario_id: Some(actor_id),
            en_nombre_de: None,
            accion: "saldo_ajustado",
            entidad: "usuario",
            entidad_id: Some(empleado_id.to_string()),
            valor_anterior: Some(json!({"disponibles": redondear(antes).to_string()})),
            valor_nuevo: Some(json!({
                "disponibles": redondear(antes + dias).to_string(),
                "dias": redondear(dias).to_string(),
                "motivo": motivo,
            })),
            ip,
        },
    )
    .await?;
    let detalle = leer_detalle(&mut transaccion, empleado_id).await?;
    transaccion.commit().await?;
    Ok(detalle)
}

/// RRHH completa la fecha de ingreso y el salario de un empleado (no los suyos). Reutiliza `usuarios::servicio::editar`,
/// que audita `usuario_editado`.
pub async fn editar_datos_laborales(
    estado: &EstadoApp,
    actor_id: u64,
    ip: Option<String>,
    empleado_id: u64,
    datos: DatosLaborales,
) -> Result<EmpleadoPublico, ErrorApi> {
    if actor_id == empleado_id {
        return Err(ErrorApi::Conflicto {
            codigo: "datos_propios",
            mensaje: "Tus propios datos laborales los cambia el Administrador.".into(),
        });
    }
    let fecha_ingreso = datos.fecha_ingreso.map(|fecha| validar_fecha_ingreso(fecha, hoy_en_panama())).transpose()?;
    {
        // La conexión se suelta antes de editar: `editar` abre su propia transacción.
        let mut conexion = estado.pool.acquire().await?;
        repo::empleado_por_id(&mut conexion, empleado_id).await?.ok_or(ErrorApi::NoEncontrado)?;
    }
    let cambios = CambiosUsuario {
        nombre: None,
        apellido: None,
        cedula: None,
        correo: None,
        rol: None,
        departamento_id: None,
        fecha_ingreso,
        salario_mensual: datos.salario_mensual,
    };
    // La ruta solo la usa RRHH (ver `rutas::datos_laborales`).
    let actor = Actor { id: actor_id, rol: Rol::Rrhh, ip };
    usuarios::servicio::editar(estado, &actor, empleado_id, cambios).await?;
    Ok(detalle_empleado(estado, empleado_id).await?.empleado)
}
