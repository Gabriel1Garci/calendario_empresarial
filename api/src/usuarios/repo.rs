//! Patrón Repositorio: único lugar con el SQL de la tabla `usuarios`; el resto del código pide datos por función.

use crate::error::ErrorApi;
use sqlx::mysql::MySqlDatabaseError;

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
    .await
    .map_err(traducir_error_de_base)?;
    Ok(resultado.last_insert_id())
}

/// Traduce errores conocidos de MariaDB: 1062 (unicidad) a 409 `correo_duplicado` o `cedula_duplicada` según la
/// clave violada, y 1452 (clave foránea) a 400 `departamento_inexistente`.
/// Se confía en la base y no en una consulta previa porque entre "consultar si existe" e "insertar" otra
/// petición podría colarse (condición de carrera); el UNIQUE y la clave foránea son la única garantía real.
fn traducir_error_de_base(error: sqlx::Error) -> ErrorApi {
    let Some(error_mysql) = error.as_database_error().and_then(|e| e.try_downcast_ref::<MySqlDatabaseError>()) else {
        return ErrorApi::from(error);
    };
    if error_mysql.number() == 1452 {
        // La única clave foránea que el usuario puede violar al guardar es `departamento_id`.
        return ErrorApi::Validacion {
            codigo: "departamento_inexistente",
            mensaje: "El departamento elegido no existe.".into(),
        };
    }
    if error_mysql.number() != 1062 {
        return ErrorApi::from(error);
    }
    // El mensaje es "Duplicate entry '<valor>' for key '<clave>'" (o '<tabla>.<clave>'); se mira solo la parte
    // posterior al último "for key" para que el valor repetido no confunda la búsqueda.
    let clave = error_mysql.message().rsplit_once("for key").map(|(_, clave)| clave.to_string()).unwrap_or_default();
    if clave.contains("correo") {
        ErrorApi::Conflicto { codigo: "correo_duplicado", mensaje: "Ya existe un usuario con ese correo.".into() }
    } else if clave.contains("cedula") {
        ErrorApi::Conflicto { codigo: "cedula_duplicada", mensaje: "Ya existe un usuario con esa cédula.".into() }
    } else {
        ErrorApi::from(error)
    }
}

/// Cuenta los usuarios registrados; sin `incluir_admins`, los administradores no cuentan.
pub async fn contar(pool: &sqlx::MySqlPool, incluir_admins: bool) -> Result<u64, ErrorApi> {
    let (total,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM usuarios WHERE (? OR rol <> 'admin')")
        .bind(incluir_admins)
        .fetch_one(pool)
        .await?;
    Ok(u64::try_from(total).unwrap_or(0))
}

/// Lista una página de usuarios ordenados de forma estable por apellido, nombre e id. Sin `incluir_admins`, los
/// administradores se excluyen antes de cortar la página, para que salga completa.
pub async fn listar_paginado(
    pool: &sqlx::MySqlPool,
    incluir_admins: bool,
    limite: u64,
    desplazamiento: u64,
) -> Result<Vec<Usuario>, ErrorApi> {
    let usuarios = sqlx::query_as::<_, Usuario>(
        "SELECT * FROM usuarios WHERE (? OR rol <> 'admin') ORDER BY apellido, nombre, id LIMIT ? OFFSET ?",
    )
    .bind(incluir_admins)
    .bind(limite)
    .bind(desplazamiento)
    .fetch_all(pool)
    .await?;
    Ok(usuarios)
}

/// Lee un usuario y bloquea su fila hasta el final de la transacción, para que dos ediciones simultáneas
/// no se pisen. Solo tiene sentido dentro de una transacción.
pub async fn buscar_por_id_para_actualizar(
    conexion: &mut sqlx::MySqlConnection,
    id: u64,
) -> Result<Option<Usuario>, ErrorApi> {
    let usuario = sqlx::query_as::<_, Usuario>("SELECT * FROM usuarios WHERE id = ? FOR UPDATE")
        .bind(id)
        .fetch_optional(conexion)
        .await?;
    Ok(usuario)
}

/// Bloquea la fila del usuario en modo compartido (`LOCK IN SHARE MODE`, el `FOR SHARE` de MariaDB) hasta el final de
/// la transacción. Se usa para quien decide una solicitud: escribir `decidida_*_por` (clave foránea a `usuarios`) ya
/// toma ese bloqueo compartido, y tomarlo antes que el del departamento evita un deadlock con `editar` (que bloquea
/// usuario y luego departamento).
pub async fn bloquear_para_lectura(conexion: &mut sqlx::MySqlConnection, id: u64) -> Result<(), ErrorApi> {
    sqlx::query("SELECT id FROM usuarios WHERE id = ? LOCK IN SHARE MODE").bind(id).fetch_optional(conexion).await?;
    Ok(())
}

/// Ids de los administradores que pueden entrar (activos y no bloqueados), bloqueando esas filas hasta el final
/// de la transacción. Un admin bloqueado no cuenta: si fuera el único que quedara, nadie podría desbloquearlo.
/// El bloqueo hace que dos peticiones simultáneas no puedan quitar a la vez a los dos últimos admins.
pub async fn bloquear_admins_utilizables(conexion: &mut sqlx::MySqlConnection) -> Result<Vec<u64>, ErrorApi> {
    let filas: Vec<(u64,)> = sqlx::query_as("SELECT id FROM usuarios WHERE rol = 'admin' AND activo = TRUE AND bloqueado = FALSE FOR UPDATE")
        .fetch_all(conexion)
        .await?;
    Ok(filas.into_iter().map(|(id,)| id).collect())
}

/// Guarda los campos editables del usuario (ya validados) y actualiza `actualizado_en`.
pub async fn actualizar<'e, E: sqlx::MySqlExecutor<'e>>(ejecutor: E, usuario: &Usuario) -> Result<(), ErrorApi> {
    sqlx::query(
        "UPDATE usuarios SET nombre = ?, apellido = ?, cedula = ?, correo = ?, rol = ?, departamento_id = ?, \
         fecha_ingreso = ?, salario_mensual = ?, actualizado_en = UTC_TIMESTAMP(3) WHERE id = ?",
    )
    .bind(&usuario.nombre)
    .bind(&usuario.apellido)
    .bind(&usuario.cedula)
    .bind(&usuario.correo)
    .bind(usuario.rol)
    .bind(usuario.departamento_id)
    .bind(usuario.fecha_ingreso)
    .bind(usuario.salario_mensual)
    .bind(usuario.id)
    .execute(ejecutor)
    .await
    .map_err(traducir_error_de_base)?;
    Ok(())
}

/// Activa o desactiva un usuario.
pub async fn poner_activo<'e, E: sqlx::MySqlExecutor<'e>>(ejecutor: E, id: u64, activo: bool) -> Result<(), ErrorApi> {
    sqlx::query("UPDATE usuarios SET activo = ?, actualizado_en = UTC_TIMESTAMP(3) WHERE id = ?")
        .bind(activo)
        .bind(id)
        .execute(ejecutor)
        .await?;
    Ok(())
}

/// Guarda el nuevo hash y baja la marca de cambio obligatorio. Acepta el pool o una transacción.
pub async fn guardar_contrasena<'e, E: sqlx::MySqlExecutor<'e>>(
    ejecutor: E,
    id: u64,
    hash: &str,
) -> Result<(), ErrorApi> {
    sqlx::query(
        "UPDATE usuarios SET hash_contrasena = ?, debe_cambiar_contrasena = FALSE, actualizado_en = UTC_TIMESTAMP(3) WHERE id = ?",
    )
    .bind(hash)
    .bind(id)
    .execute(ejecutor)
    .await?;
    Ok(())
}

/// Guarda un hash nuevo como contraseña temporal: obliga a cambiarla al entrar y deja la cuenta libre
/// (sin bloqueo ni intentos fallidos). Acepta el pool o una transacción.
pub async fn guardar_contrasena_temporal<'e, E: sqlx::MySqlExecutor<'e>>(
    ejecutor: E,
    id: u64,
    hash: &str,
) -> Result<(), ErrorApi> {
    sqlx::query(
        "UPDATE usuarios SET hash_contrasena = ?, debe_cambiar_contrasena = TRUE, intentos_fallidos = 0, \
         bloqueado = FALSE, actualizado_en = UTC_TIMESTAMP(3) WHERE id = ?",
    )
    .bind(hash)
    .bind(id)
    .execute(ejecutor)
    .await?;
    Ok(())
}

/// Quita el bloqueo y reinicia el contador de intentos fallidos.
pub async fn desbloquear<'e, E: sqlx::MySqlExecutor<'e>>(ejecutor: E, id: u64) -> Result<(), ErrorApi> {
    sqlx::query("UPDATE usuarios SET bloqueado = FALSE, intentos_fallidos = 0, actualizado_en = UTC_TIMESTAMP(3) WHERE id = ?")
        .bind(id)
        .execute(ejecutor)
        .await?;
    Ok(())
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
/// El Admin nunca se bloquea por fallos (regla del dueño: si quedara bloqueado y fuera el único, nadie podría
/// desbloquearlo): sus intentos se cuentan y se auditan igual, pero `bloqueado` queda en falso.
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
        "UPDATE usuarios SET bloqueado = (rol <> 'admin' AND intentos_fallidos + 1 >= 5), \
         intentos_fallidos = intentos_fallidos + 1 WHERE id = ?",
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
