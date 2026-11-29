# RRHH gestiona usuarios — Diseño corto

**Estado:** aprobado por Gabriel (2026-11-29). Plan: `../plans/2026-11-29-usuarios-rrhh.md`.
**Cambia:** `2026-11-26-gestio-libre-design.md` §3 (roles), §7 (pantalla Usuarios) y §9 (usuarios y bloqueo).

## Qué y por qué

RRHH crea usuarios, los modifica y les recupera la contraseña. El único usuario que RRHH no puede ver es el Admin.
Hoy RRHH ve la lista completa, solo de lectura, porque el diseño del 26 de noviembre reservaba la gestión al Admin. [Corrección de Gabriel, 2026-11-29]

## Reglas

| Acción de RRHH | Sobre colaborador, supervisor y gerencia | Sobre otra persona de RRHH | Sobre sí mismo | Sobre el Admin |
|---|---|---|---|---|
| Ver en la lista | Sí | Sí | Sí | **No** (ni cuenta en el total) |
| Crear | Sí | No [Decidido] | — | No |
| Editar datos | Sí | Sí | No | 404 |
| Cambiar el rol | Sí, entre esos tres roles | No [Decidido] | No | 404 |
| Activar, desactivar, desbloquear | Sí | Sí | No | 404 |
| Contraseña temporal | Sí (ya existe) | **No: solo el Admin** [Decidido: opción A] | No | 404 |

- **Admin:** conserva todo lo que hace hoy, sin cambios.
- **Roles que RRHH puede dar o quitar:** colaborador, supervisor y gerencia. Nunca RRHH ni Admin. [Decidido]
- **Por qué RRHH no da ni quita el rol RRHH:** si pudiera, la opción A se saltaría de dos formas.
  1. Bajar a un compañero a colaborador, ponerle una contraseña temporal y devolverle el rol.
  2. Crear una segunda cuenta de RRHH, entrar con ella y cambiarse el salario.
- **Admin invisible:** para RRHH responde 404, igual que un id que no existe. El mensaje de correo o cédula repetidos se mantiene aunque coincidan con los del Admin.
- **El Admin no es colaborador:** revisa, crea a las personas de RRHH y administra. No cuenta en la cantidad de personas de un departamento, la consulte quien la consulte. [Decidido por Gabriel, 2026-11-29]

## Enfoques considerados

1. **Reglas en `usuarios/servicio.rs`, con funciones puras** (elegido): el servicio ya bloquea la fila antes de decidir, así que un cambio de rol simultáneo no elude la regla. Es como funciona hoy `puede_asignar_contrasena_temporal`.
2. **Rutas separadas para RRHH:** duplicaría los seis controladores y sus pruebas.
3. **Ocultar solo en la web:** no protege nada; la API seguiría entregando los datos del Admin.

## Cómo

**API**
- `usuarios/reglas.rs` (nuevo, puro): qué usuarios ve cada rol, a quién gestiona y qué cambios de rol puede hacer. Ahí se muda `puede_asignar_contrasena_temporal`.
- `rutas.rs`: crear, editar, activar, desactivar y desbloquear aceptan Admin y RRHH.
- `servicio.rs`: recibe el rol del actor y comprueba la regla con la fila ya bloqueada. El orden de bloqueo no cambia.
- `repo.rs`: `contar` y `listar_paginado` excluyen al Admin cuando consulta RRHH.
- Errores: 404 sobre el Admin; 409 `usuario_propio` sobre sí mismo (la contraseña temporal propia sigue en 403); 403 para un rol no permitido o la contraseña de otra persona de RRHH.
- `PUT /api/empleados/{id}/datos-laborales` sigue igual para RRHH.
- La auditoría no cambia: cada acción ya registra quién la hizo.

**Web**
- RRHH ve *Nuevo usuario* y los botones de cada fila según las reglas; en su propia fila, ninguno.
- El formulario de RRHH ofrece tres roles. Al editar a otra persona de RRHH, el rol se muestra sin poder cambiarlo.

**Documentos:** diseño principal, README y mapa de código.

## Pruebas

- **API:** tabla completa actor × objetivo × acción; el Admin no aparece ni cuenta; 404 por id directo; los dos atajos de arriba fallan; RRHH no se edita a sí mismo; cambio de rol simultáneo.
- **Web:** botones por fila, roles del formulario y mensajes de error.
- **QA:** spec `07`: RRHH crea a un colaborador, lo edita, lo desactiva y reactiva, y le recupera la contraseña; no ve al Admin. Se ajusta 02, donde RRHH era de solo lectura.

## Fuera de alcance

- Recuperar la contraseña por correo (sigue para después de la entrega).
- Si la consulta de auditoría (rebanada 7) debe ocultar a RRHH las acciones del Admin: se decide en esa rebanada.
