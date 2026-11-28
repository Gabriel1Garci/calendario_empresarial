//! Pruebas del esquema de la rebanada 1: precargas de la migración 0002 y la clave foránea de usuarios.
//! Patrón: pruebas de integración contra MariaDB real (`#[sqlx::test]` aplica las migraciones).

mod comun;

use gestio_api::roles::Rol;
use sqlx::MySqlPool;

use comun::crear_usuario;

#[sqlx::test]
async fn migracion_precarga_feriados_de_2026_y_2027(pool: MySqlPool) {
    let total: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM feriados WHERE precargado")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(total, 20);
    let nombre: String = sqlx::query_scalar("SELECT nombre FROM feriados WHERE fecha = '2026-12-20'")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(nombre, "Día de Duelo Nacional");
}

#[sqlx::test]
async fn migracion_precarga_recursos_humanos_con_horario(pool: MySqlPool) {
    let (id, por_dia, por_hora): (u64, u32, u32) = sqlx::query_as(
        "SELECT id, limite_por_dia, limite_por_hora FROM departamentos WHERE nombre = 'Recursos Humanos'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!((por_dia, por_hora), (1, 1));
    let (dias, entrada, salida): (String, String, String) = sqlx::query_as(
        "SELECT dias_laborables, CAST(hora_entrada AS CHAR), CAST(hora_salida AS CHAR) \
         FROM horarios_base WHERE departamento_id = ?",
    )
    .bind(id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(dias, "lun,mar,mie,jue,vie");
    assert_eq!((entrada.as_str(), salida.as_str()), ("08:00:00", "17:00:00"));
}

#[sqlx::test]
async fn usuario_con_departamento_inexistente_falla_por_clave_foranea(pool: MySqlPool) {
    let id = crear_usuario(&pool, "ana@empresa.com", "clave-segura-123", Rol::Colaborador, false).await;
    let error = sqlx::query("UPDATE usuarios SET departamento_id = 9999 WHERE id = ?")
        .bind(id)
        .execute(&pool)
        .await
        .unwrap_err();
    let numero = error.as_database_error().and_then(|e| e.try_downcast_ref::<sqlx::mysql::MySqlDatabaseError>()).map(|e| e.number());
    assert_eq!(numero, Some(1452));
}
