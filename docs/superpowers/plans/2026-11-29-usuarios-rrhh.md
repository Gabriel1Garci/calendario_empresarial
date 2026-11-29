# RRHH gestiona usuarios — Plan de implementación

**Goal:** RRHH crea usuarios, los modifica y les recupera la contraseña, sin poder ver al Admin ni manejar el rol RRHH.

**Spec:** [diseño corto](../specs/2026-11-29-usuarios-rrhh-design.md), aprobado por Gabriel el 2026-11-29. A pedido suyo, las cuatro tareas se hicieron seguidas y van en un solo PR.

## Reglas globales

- Reglas como funciones puras en `usuarios/reglas.rs`; `usuarios/servicio.rs` las aplica con la fila ya bloqueada y las rutas solo exigen Admin o RRHH. La web las repite únicamente para mostrar u ocultar botones.
- No cambia el orden de bloqueo (administradores → usuario → departamento → solicitudes). Sin migraciones nuevas.
- El Admin conserva todo lo que hacía.

## Casos que más pueden fallar (cada uno tiene su prueba)

1. RRHH baja a un compañero a colaborador, o se crea otra cuenta de RRHH → 403 y nada cambia: `rrhh_no_da_ni_quita_el_rol_rrhh_ni_admin`, `rrhh_no_crea_rrhh_ni_admin`.
2. El Admin asciende a alguien a RRHH mientras RRHH le cambia el rol → siempre termina en RRHH: `ascender_y_cambiar_rol_a_la_vez`.
3. El Admin queda en medio de la paginación → la página de RRHH sale completa y el total no lo cuenta: `rrhh_no_ve_al_admin_en_la_lista`.
4. Fecha de ingreso futura escrita desde Usuarios → 400, como en *Empleados*: `rrhh_no_escribe_una_fecha_de_ingreso_futura`.
5. Editar a un compañero de RRHH mandando su mismo rol → 200, no es un cambio: `rrhh_edita_los_datos_de_otra_persona_de_rrhh`.

## Decisiones de este plan (para que Gabriel las revise)

- **Contraseña temporal sobre uno mismo** sigue en 403, como antes. Las demás acciones de RRHH sobre sí mismo dan 409 `usuario_propio`.
- **La fecha de ingreso** que escribe RRHH en Usuarios no puede ser futura ni anterior a 1950. El Admin sigue sin ese límite. Por eso `validar_fecha_ingreso` se mudó de `saldo/reglas.rs` a `validacion.rs`.
- **Mensaje de usuario bloqueado:** *"Tu usuario está bloqueado. Pide a Recursos Humanos o al administrador que lo desbloquee."*
- **`Actor`** (id, rol, ip) reemplaza los parámetros sueltos `actor_id` e `ip` en el servicio de usuarios.

## Tareas

- [x] **1. API: RRHH no ve al Admin.** `usuarios/{reglas,modelo,repo,servicio,rutas}.rs`.
- [x] **2. API: RRHH crea, edita, activa, desactiva y desbloquea.** Lo anterior más `validacion.rs`, `error.rs` y `saldo/{reglas,servicio}.rs`.
- [x] **3. Web:** `usuarios/{roles,pantalla_usuarios,formulario_usuario}.dart`.
- [x] **4. QA 01–07, documentos y verificación final.**
- [x] **5. API: el Admin no cuenta en las personas del departamento.** `departamentos/repo.rs`; prueba `el_admin_no_cuenta_en_la_cantidad_de_personas`.
