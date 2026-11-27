//! Patrón Repositorio: único lugar con el SQL de la tabla `usuarios`; el resto del código pide datos por función.

use crate::error::ErrorApi;
use crate::usuarios::modelo::{normalizar_correo, NuevoUsuario, Usuario};

/// Busca por correo (el correo recibido ya debe venir normalizado).
pub async fn buscar_por_correo(pool: &sqlx::MySqlPool, correo: &str) -> Result<Option<Usuario>, ErrorApi> {
    let usuario = sqlx::query_as::<_, Usuario>("SELECT * FROM usuarios WHERE correo = ?")
        .bind(correo)
        .fetch_optional(pool)
        .await?;
    Ok(usuario)
}

/// Busca por id.
pub async fn buscar_por_id(pool: &sqlx::MySqlPool, id: u64) -> Result<Option<Usuario>, ErrorApi> {
    let usuario = sqlx::query_as::<_, Usuario>("SELECT * FROM usuarios WHERE id = ?")
        .bind(id)
        .fetch_optional(pool)
        .await?;
    Ok(usuario)
}

/// Inserta un usuario con el hash ya calculado y devuelve su id. Acepta el pool o una transacción.
/// Siempre queda con `debe_cambiar_contrasena = TRUE` (valor por defecto de la tabla).
pub async fn insertar<'e, E: sqlx::MySqlExecutor<'e>>(
    ejecutor: E,
    nuevo: &NuevoUsuario,
    hash: &str,
) -> Result<u64, ErrorApi> {
    let resultado = sqlx::query(
        "INSERT INTO usuarios \
         (nombre, apellido, cedula, correo, rol, departamento_id, fecha_ingreso, salario_mensual, \
          hash_contrasena, creado_en, actualizado_en) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, UTC_TIMESTAMP(3), UTC_TIMESTAMP(3))",
    )
    .bind(&nuevo.nombre)
    .bind(&nuevo.apellido)
    .bind(&nuevo.cedula)
    .bind(normalizar_correo(&nuevo.correo))
    .bind(nuevo.rol)
    .bind(nuevo.departamento_id)
    .bind(nuevo.fecha_ingreso)
    .bind(nuevo.salario_mensual)
    .bind(hash)
    .execute(ejecutor)
    .await?;
    Ok(resultado.last_insert_id())
}

/// Indica si ya existe al menos un administrador activo.
pub async fn existe_admin_activo(pool: &sqlx::MySqlPool) -> Result<bool, ErrorApi> {
    let (cantidad,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM usuarios WHERE rol = 'admin' AND activo = TRUE")
        .fetch_one(pool)
        .await?;
    Ok(cantidad > 0)
}

/// Indica si ya hay un usuario (activo o no) con esa cédula o ese correo.
pub async fn existe_cedula_o_correo(pool: &sqlx::MySqlPool, cedula: &str, correo: &str) -> Result<bool, ErrorApi> {
    let (cantidad,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM usuarios WHERE cedula = ? OR correo = ?")
        .bind(cedula)
        .bind(correo)
        .fetch_one(pool)
        .await?;
    Ok(cantidad > 0)
}

/// Suma un intento fallido y bloquea el usuario al llegar a 5; devuelve si quedó bloqueado.
///
/// Es un solo UPDATE atómico (nunca leer, sumar en Rust y escribir) para que los fallos simultáneos no se pierdan.
/// MariaDB evalúa los SET de izquierda a derecha y los últimos ven el valor ya actualizado, por eso `bloqueado`
/// va primero: ahí `intentos_fallidos` todavía tiene el valor viejo y `+ 1 >= 5` bloquea en el quinto fallo
/// (si fuera después, bloquearía en el cuarto).
/// El UPDATE y la lectura van en una transacción: el UPDATE retiene el candado de la fila y la lectura
/// ve exactamente el resultado de este intento, no el de otro simultáneo.
pub async fn registrar_fallo(pool: &sqlx::MySqlPool, id: u64) -> Result<bool, ErrorApi> {
    let mut transaccion = pool.begin().await?;
    sqlx::query(
        "UPDATE usuarios SET bloqueado = (intentos_fallidos + 1 >= 5), intentos_fallidos = intentos_fallidos + 1 \
         WHERE id = ?",
    )
    .bind(id)
    .execute(&mut *transaccion)
    .await?;
    let (bloqueado,): (bool,) = sqlx::query_as("SELECT bloqueado FROM usuarios WHERE id = ?")
        .bind(id)
        .fetch_one(&mut *transaccion)
        .await?;
    transaccion.commit().await?;
    Ok(bloqueado)
}

/// Pone en cero los intentos fallidos tras un login correcto.
pub async fn reiniciar_intentos(pool: &sqlx::MySqlPool, id: u64) -> Result<(), ErrorApi> {
    sqlx::query("UPDATE usuarios SET intentos_fallidos = 0 WHERE id = ?")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}
