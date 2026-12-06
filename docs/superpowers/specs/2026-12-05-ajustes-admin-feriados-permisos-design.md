# Ajustes tras la Rebanada 7: contraseña del Admin, feriados de varios días y recurrentes, permiso por horas de varios días

Estado: **Aprobado** por Gabriel (2026-12-05). Pedido por Gabriel al probar la app con el usuario Admin y cargando Carnaval.

## Por qué

- El Admin no puede poner una contraseña temporal a un supervisor creado por RRHH: hoy solo puede ponérsela a RRHH.
- Carnaval son varios días seguidos y cambia de fecha cada año: cargarlo día por día es lento.
- Los feriados de fecha fija (1 de enero, 3 de noviembre…) solo están precargados para 2026 y 2027.
- Un permiso por horas solo puede ser de un día; alguien con una terapia de 2:00 a 4:00 p. m. toda la semana tiene que pedir cinco.

Fuera de este cambio (decidido por Gabriel): un registro de errores dentro de la app. Los errores se miran con
`docker compose logs api`.

## 1. Contraseña temporal del Admin

- **Decidido:** el Admin puede asignar una contraseña temporal a **cualquier usuario** (colaborador, supervisor, Gerencia, RRHH), sin
  importar quién lo creó. Nunca a sí mismo: su contraseña la cambia desde su propia cuenta.
- RRHH sigue igual: a colaborador, supervisor y Gerencia; nunca a otra persona de RRHH ni al Admin.
- Cambia la regla `puede_asignar_contrasena_temporal` en la API y `puedeAsignarContrasenaTemporal` en la web (el botón
  *Contraseña temporal* aparece en esas filas). Auditoría igual que hoy (`contrasena_temporal_asignada`).
- Hay **un solo Admin** en la app (Gabriel, 2026-12-05): no existe el caso de un Admin asignando a otro.

## 2. Feriados: rango de días y "Se repite cada año"

**Decidido (opción A):** una marca *Se repite cada año* en el feriado; se guarda una vez y vale ese día y mes todos los años.

- El formulario de nuevo feriado pide *Nombre*, *Desde*, *Hasta* (opcional; vacío = un solo día) y la casilla *Se repite cada año*.
- Con rango se crea **un feriado por día**, todos con el mismo nombre, en una sola operación: si alguna fecha choca no se crea ninguno y
  el aviso dice cuál (*Ya hay un feriado el 16-02-2027*).
- Un feriado recurrente vale desde el año de su fecha en adelante (mi call: así no cambia el pasado). Choca con otro feriado
  activo del mismo día y mes (recurrente o no) en esos años.
- Editar sigue siendo por día; el diálogo de editar también muestra la casilla *Se repite cada año*. Desactivar un recurrente lo
  quita de todos los años.
- La lista por año muestra los recurrentes en cada año, con la etiqueta *Cada año*.
- Los feriados precargados (todos de fecha fija) pasan a ser recurrentes: se marca la fila de 2026 y se borra la copia precargada
  de 2027 del mismo día y mes.
- Mi call: no se permite *Se repite cada año* en un 29 de febrero. Rango máximo de 31 días.
- Toda la app lee los feriados por dos funciones de `api/src/feriados/repo.rs` (`feriados_activos_entre` y
  `feriados_con_nombre_entre`); el cambio de consulta vive ahí, así cupos, calendario, horas extra y planilla lo ven sin cambios.

## 3. Permiso por horas de varios días

**Decidido (opción A):** las mismas horas en cada día del rango.

- El formulario de permiso por horas muestra *Fecha de inicio*, *Fecha de fin*, *Hora de inicio* y *Hora de fin*.
- Es **una sola solicitud**: se aprueba, rechaza, devuelve o cancela completa.
- Ocupa la franja de horas en **cada día laboral** del rango (mismo criterio que el permiso de día: días del horario del departamento,
  sin feriados). Si al aprobar otra solicitud se llena la franja en cualquiera de esos días, esta se devuelve con el aviso de
  siempre.
- Planilla (permiso sin goce): descuenta las horas de cada día laboral del rango. Calendario: sale en cada día laboral con sus horas.
  Panel de Gerencia: las horas de permiso suman todos los días.
- Mismo límite de rango que el permiso de día. Vacaciones, permiso de día, incapacidad (tipo de permiso) y ausencias ya admiten
  rango: no cambian.

## Enfoques considerados

- Recurrentes: **A) marca "Se repite cada año"** (elegida: una sola fila, sin fecha de vencimiento, un solo lugar de consulta) frente
  a B) copias para 5 años (más filas que mantener y se acaba).
- Permiso por horas: **A) mismas horas cada día** (elegida: encaja con el cupo por franja de hoy) frente a B) tramo corrido de un día
  y hora a otro (mezcla cupo de día y de franja; mucho más complejo).

## Para quien construya

Las pruebas existentes que asumen "permiso por horas = un día" (API, web y QA) se ajustan. Los nombres de campos y códigos de error
siguen el estilo de cada módulo.
