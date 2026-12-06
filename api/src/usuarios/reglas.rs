//! Patrón Política de permisos (funciones puras): quién ve, crea, gestiona y cambia el rol de quién, sin HTTP ni SQL.
//! Diseño: docs/superpowers/specs/2026-11-29-usuarios-rrhh-design.md.

use crate::error::ErrorApi;
use crate::roles::Rol;
use crate::usuarios::modelo::{Actor, Usuario};

/// Roles que RRHH puede crear, dar y quitar. El rol RRHH no está: si RRHH pudiera manejarlo, se saltaría que solo
/// el Admin pone la contraseña de una persona de RRHH (bajándola de rol) o se crearía una segunda cuenta propia.
fn es_rol_que_maneja_rrhh(rol: Rol) -> bool {
    matches!(rol, Rol::Colaborador | Rol::Supervisor | Rol::Gerencia)
}

/// ¿El actor puede ver a un usuario con ese rol? El Admin ve a todos; para RRHH el Admin no existe.
pub fn ve_a(actor: Rol, objetivo: Rol) -> bool {
    match actor {
        Rol::Admin => true,
        Rol::Rrhh => objetivo != Rol::Admin,
        _ => false,
    }
}

/// ¿El actor puede crear un usuario con ese rol?
pub fn puede_crear(actor: Rol, rol_nuevo: Rol) -> bool {
    match actor {
        Rol::Admin => true,
        Rol::Rrhh => es_rol_que_maneja_rrhh(rol_nuevo),
        _ => false,
    }
}

/// ¿El actor puede pasar a alguien de un rol a otro? Dejar el mismo rol no es un cambio y siempre se permite.
pub fn puede_cambiar_rol(actor: Rol, anterior: Rol, nuevo: Rol) -> bool {
    anterior == nuevo
        || match actor {
            Rol::Admin => true,
            Rol::Rrhh => es_rol_que_maneja_rrhh(anterior) && es_rol_que_maneja_rrhh(nuevo),
            _ => false,
        }
}

/// Quién puede asignar una contraseña temporal a quién (diseño de ajustes 2026-12-05): RRHH a colaborador,
/// supervisor y gerencia; el Admin a cualquiera menos a otro Admin. Al Admin nadie se la asigna: su acceso no
/// depende de otra persona.
pub fn puede_asignar_contrasena_temporal(actor: Rol, objetivo: Rol) -> bool {
    match actor {
        Rol::Rrhh => es_rol_que_maneja_rrhh(objetivo),
        Rol::Admin => objetivo != Rol::Admin,
        _ => false,
    }
}

/// Exige que el actor pueda gestionar (editar, activar, desactivar, desbloquear) a ese usuario: 404 si no lo ve y
/// 409 `usuario_propio` si RRHH actúa sobre sí mismo. Se llama con la fila del usuario ya bloqueada.
pub fn exigir_gestion(actor: &Actor, objetivo: &Usuario) -> Result<(), ErrorApi> {
    if !ve_a(actor.rol, objetivo.rol) {
        return Err(ErrorApi::NoEncontrado);
    }
    if actor.rol == Rol::Rrhh && actor.id == objetivo.id {
        return Err(ErrorApi::Conflicto {
            codigo: "usuario_propio",
            mensaje: "Tus propios datos de usuario los cambia el Administrador.".into(),
        });
    }
    Ok(())
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use chrono::NaiveDateTime;
    use Rol::{Admin, Colaborador, Gerencia, Rrhh, Supervisor};

    const TODOS: [Rol; 5] = [Colaborador, Supervisor, Rrhh, Gerencia, Admin];

    fn actor(id: u64, rol: Rol) -> Actor {
        Actor { id, rol, ip: None }
    }

    fn usuario(id: u64, rol: Rol) -> Usuario {
        Usuario {
            id,
            nombre: "Luis".into(),
            apellido: "Prueba".into(),
            cedula: "1".into(),
            correo: "luis@x.com".into(),
            rol,
            departamento_id: None,
            fecha_ingreso: None,
            salario_mensual: None,
            hash_contrasena: String::new(),
            debe_cambiar_contrasena: false,
            intentos_fallidos: 0,
            bloqueado: false,
            activo: true,
            creado_en: NaiveDateTime::default(),
            actualizado_en: NaiveDateTime::default(),
        }
    }

    #[test]
    fn quien_ve_a_quien() {
        for actor in TODOS {
            for objetivo in TODOS {
                let esperado =
                    matches!((actor, objetivo), (Admin, _) | (Rrhh, Colaborador | Supervisor | Rrhh | Gerencia));
                assert_eq!(ve_a(actor, objetivo), esperado, "{actor:?} -> {objetivo:?}");
            }
        }
    }

    #[test]
    fn roles_que_crea_cada_quien() {
        for actor in TODOS {
            for nuevo in TODOS {
                let esperado = matches!((actor, nuevo), (Admin, _) | (Rrhh, Colaborador | Supervisor | Gerencia));
                assert_eq!(puede_crear(actor, nuevo), esperado, "{actor:?} crea {nuevo:?}");
            }
        }
    }

    #[test]
    fn cambios_de_rol_permitidos() {
        let maneja = [Colaborador, Supervisor, Gerencia];
        for actor in TODOS {
            for anterior in TODOS {
                for nuevo in TODOS {
                    let esperado = anterior == nuevo
                        || actor == Admin
                        || (actor == Rrhh && maneja.contains(&anterior) && maneja.contains(&nuevo));
                    assert_eq!(puede_cambiar_rol(actor, anterior, nuevo), esperado, "{actor:?}: {anterior:?} -> {nuevo:?}");
                }
            }
        }
    }

    #[test]
    fn gestion_de_rrhh() {
        let rrhh = actor(1, Rrhh);
        assert!(matches!(exigir_gestion(&rrhh, &usuario(2, Admin)), Err(ErrorApi::NoEncontrado)));
        assert!(matches!(
            exigir_gestion(&rrhh, &usuario(1, Rrhh)),
            Err(ErrorApi::Conflicto { codigo: "usuario_propio", .. })
        ));
        for rol in [Rrhh, Colaborador, Supervisor, Gerencia] {
            assert!(exigir_gestion(&rrhh, &usuario(2, rol)).is_ok(), "{rol:?}");
        }
    }

    #[test]
    fn el_admin_gestiona_a_todos_y_a_si_mismo() {
        for rol in TODOS {
            assert!(exigir_gestion(&actor(1, Admin), &usuario(2, rol)).is_ok(), "{rol:?}");
        }
        assert!(exigir_gestion(&actor(1, Admin), &usuario(1, Admin)).is_ok());
    }

    /// Tabla completa de la regla de contraseña temporal: RRHH -> {colaborador, supervisor, gerencia} y
    /// Admin -> todos menos el Admin; todo lo demás se rechaza.
    #[test]
    fn quien_puede_asignar_contrasena_temporal() {
        for actor in TODOS {
            for objetivo in TODOS {
                let esperado =
                    matches!(
                    (actor, objetivo),
                    (Rrhh, Colaborador | Supervisor | Gerencia) | (Admin, Colaborador | Supervisor | Gerencia | Rrhh)
                );
                assert_eq!(puede_asignar_contrasena_temporal(actor, objetivo), esperado, "{actor:?} -> {objetivo:?}");
            }
        }
    }
}
