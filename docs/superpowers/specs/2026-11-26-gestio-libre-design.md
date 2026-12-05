# Diseño — Gestio Libre (entrega universitaria del 14 de diciembre de 2026)

- **Fecha:** 2026-11-26
- **Estado:** aprobado por Gabriel (2026-11-26)
- **Base:** PRD del 2026-11-11 (guardado en el proyecto Stitch "Gestio Libre"), con los cambios acordados el 2026-11-26. Si este documento y el PRD se contradicen, **manda este documento**.
- **Convención:** **[Decidido]** = lo decidió Gabriel. **[Propuesta]** = lo propuso Claude y Gabriel no lo objetó o lo aceptó en bloque. **[A confirmar]** = conviene validarlo con el profesor; el sistema debe permitir cambiarlo sin tocar código.

---

## 1. Qué es y por qué

App **web** para que los trabajadores de **una empresa en Panamá** soliciten vacaciones y permisos, reporten ausencias, tardanzas y horas extra, y para que supervisores y RRHH las aprueben. La app impide que un departamento quede sin personal (límites de personas fuera por día y por franja horaria), calcula el saldo de vacaciones desde la fecha de ingreso y genera la **planilla quincenal** con su recibo en PDF.

**Por qué:** es el proyecto de la materia **Tópicos Especiales**. La entrega y sustentación es el **14 de diciembre de 2026**. Más adelante Gabriel quiere venderla a varias empresas, pero eso **no** es parte de esta entrega.

**Qué es el éxito:** el 14 de diciembre, en la sustentación, se puede recorrer de punta a punta, con usuarios de cada rol: pedir un permiso, aprobarlo en dos niveles, ver cómo se bloquea un día lleno y cómo se devuelven las solicitudes que compiten, registrar horas extra y tardanzas, cerrar una quincena y descargar el recibo en PDF con cifras que se pueden explicar línea por línea.

## 2. Objetivos, no-objetivos y anti-objetivos

**Objetivos (entrega del 14-dic)**
1. Inicio de sesión con 5 roles.
2. Departamentos con supervisor y dos límites configurables por RRHH.
3. Vacaciones y permisos con flujo supervisor → RRHH y devolución automática cuando se llena el cupo.
4. Saldo de vacaciones automático.
5. Ausencias, tardanzas y horas extra con su flujo de aprobación.
6. Calendario de quién está fuera.
7. Planilla quincenal y recibo en PDF.
8. Panel de Gerencia (solo lectura).
9. Auditoría de cada movimiento de cada persona.

**No-objetivos (para después, no se construyen ahora)** [Decidido]
- Multiempresa / SaaS (planes, licencias, alta de empresas).
- Android, Windows e iOS. **Solo web.**
- Recuperación de contraseña por correo.
- Horarios rotativos y su aprobación (en la entrega solo existe el horario base de cada departamento).
- Importación desde Excel.
- Adjuntos (certificados, constancias).
- Notificaciones dentro de la app (campana).
- Panel del Admin con salud de la app y logs.
- Reportes exportables (PDF/CSV de reportes).
- Eliminación de datos por Ley 81.
- Planilla: décimo tercer mes, préstamos, liquidación por despido, archivo ACH, exportación CSV.
- Marcación con reloj biométrico, login biométrico, QR y formatos MITRADEL en el recibo.
- Horas compensatorias (las horas extra se pagan en dinero).

**Anti-objetivos (fracaso aunque "funcione")**
- Que una regla (cupo, saldo, horario, flujo de aprobación) se valide solo en la pantalla y se pueda saltar llamando a la API.
- Que un departamento quede por encima de su límite. **No hay excepción ni "override" de RRHH.** [Decidido]
- Que una cifra de la planilla no se pueda rastrear hasta los registros aprobados que la originaron.
- Que se pueda editar o borrar la auditoría desde la app.
- Llegar al 14-dic con todo a medias en vez de un recorrido completo que funcione.

## 3. Restricciones

- **Stack** [Decidido]: backend en **Rust**, frontend en **Flutter web**, base de datos **MariaDB**. Backend y base de datos en **Docker** (solo entorno de desarrollo por ahora).
- **Reglas del repositorio** (README): seguridad primero (OWASP Top 10 / ASVS nivel 2 como guía), dependencias mínimas con versiones fijadas y revisadas con `cargo deny check`, **código en español** y fácil de leer, secretos solo en `.env` (nunca en el repositorio), sin npm (si alguna vez hace falta JavaScript, pnpm).
- **Código legible para Gabriel** [Decidido]: nombres de funciones, variables y módulos en español y descriptivos. Se usan **patrones de diseño explícitos** (capas rutas → servicio → repositorio, DTO, máquina de estados para los flujos, Estrategia para recargos y deducciones), nombrados en el comentario de cabecera de cada archivo. Gabriel revisa el código además del revisor automático.
- **Reparto de trabajo** [Decidido]: Opus planea y orquesta; **Sonnet escribe el código, las pruebas unitarias y las de integración**; Haiku lee y explora.
- **Diseño visual:** sale de Stitch (proyecto "Gestio Libre"). **Stitch manda en lo visual; este documento manda en la lógica.** Las cifras, nombres y reglas que aparecen en las maquetas de Stitch son datos de ejemplo inconsistentes entre sí y **no** se toman como reglas.
- **País y zona horaria:** Panamá, `America/Panama` (UTC−5, sin horario de verano). Moneda: balboa / dólar (B/. = USD).
- **Idioma de la app:** español.
- **Tiempo:** 18 días calendario (26-nov → 14-dic), incluyendo pruebas y preparación de la sustentación.

## 4. Enfoques considerados

| Enfoque | Qué es | A favor | En contra |
|---|---|---|---|
| **A. Funcionalidades completas, 3 contenedores** (elegido) | `mariadb` + `api` (Rust) + `web` (nginx sirve Flutter y reenvía `/api` a la api). Se construye una funcionalidad completa a la vez: BD → API → pantalla → pruebas. | Algo demostrable desde la primera semana; si el tiempo se acaba se recorta lo último, no la mitad de todo. Mismo origen: sesión en cookie `HttpOnly`, sin CORS. | Hay que definir bien el orden de las funcionalidades. |
| B. Por capas | Todo el backend primero, luego todo el frontend. | Backend coherente de una vez. | No hay pantallas hasta la segunda semana; los desajustes entre API y pantallas aparecen tarde, sin margen. |
| C. Un solo contenedor | Rust sirve también los archivos de Flutter. | Un contenedor menos. | Mezcla responsabilidades y no ahorra nada importante. |

**Elegido: A.** [Decidido]

## 5. Roles y permisos

Cada usuario tiene **un solo rol**. [Propuesta]

| Rol | Qué hace | ¿Pide días / registra? |
|---|---|---|
| **Colaborador** | Pide vacaciones y permisos; reporta ausencias, tardanzas y horas extra; ve su saldo, su historial, el calendario de su departamento y sus recibos. | Sí |
| **Supervisor** (líder de un departamento) | Todo lo del colaborador + bandeja de aprobación de su departamento (primer nivel). Marca "con goce / sin goce" en permisos y revisa el desglose de recargos de las horas extra. | Sí; lo suyo va **directo a RRHH** |
| **RRHH** | Aprobación final; crea departamentos y asigna supervisor; configura límites, horario base, feriados adicionales, catálogos (tipos de permiso, motivos de ausencia, recargos de horas extra); valida ausencias y tardanzas; ajusta saldos; completa los datos laborales (salario, fecha de ingreso); genera y cierra la planilla; **crea y gestiona usuarios** con rol colaborador, supervisor o gerencia y les **pone una contraseña temporal**; edita a otras personas de RRHH, pero no les cambia el rol ni la contraseña; **no ve al Admin** ni se gestiona a sí misma ([detalle](2026-11-29-usuarios-rrhh-design.md)) [Decidido por Gabriel, 2026-11-29]. | Sí; lo suyo se **autoaprueba** con auditoría y advertencias (regla del PRD) |
| **Gerencia** | Solo lectura: quién falta, quién acumula ausencias, tardanzas y horas extra, saldos. No modifica nada. | No |
| **Admin** (Gabriel) | Crea, edita, desactiva y desbloquea usuarios y asigna rol y departamento. Es el **único que da o quita los roles RRHH y Admin** y el **único que pone una contraseña temporal a RRHH**. | No |

- Un colaborador o supervisor pertenece a **un solo departamento**; un supervisor lidera **un solo departamento** y **cuenta** en los límites de su departamento (D-02 del PRD).
- Si un departamento **no tiene supervisor**, las solicitudes de su gente van directo a RRHH (D-03).
- **Usuarios RRHH:** pertenecen al departamento "Recursos Humanos", que también tiene límites. [Propuesta]

## 6. Reglas de negocio

### 6.1 Tipos de registro

| Tipo | Cuándo | Unidad | Flujo | ¿Descuenta vacaciones? | ¿Ocupa cupo? |
|---|---|---|---|---|---|
| **Vacaciones** | Antes | Días enteros (rango) | Supervisor → RRHH | Sí | Límite por día |
| **Permiso de día completo** | Antes | 1 o más días enteros | Supervisor → RRHH | No | Límite por día |
| **Permiso por horas** | Antes | Desde 30 min, en bloques de 30 min, dentro del horario, menos de una jornada | Supervisor → RRHH | No | Límite por hora (franja) |
| **Ausencia** | Después | Día(s) | Registrada → RRHH: Justificada / Injustificada | No | No (ya ocurrió) |
| **Tardanza** | Después | Minutos de retraso respecto a la hora de entrada del horario | Registrada → RRHH: Justificada / Injustificada | No | No |
| **Horas extra** | Después | Hora inicio y fin (bloques de 30 min) | Supervisor (marca tipo) → RRHH confirma | No | No |

- Bloques de 30 minutos en permisos y horas extra. [Propuesta]
- **Permisos y licencias** usan un **catálogo configurable por RRHH** (ej.: cita médica, trámite personal, matrimonio, duelo, cumpleaños, maternidad, incapacidad CSS). Cada tipo del catálogo indica si por defecto es **con o sin goce**. [Propuesta]
- **Ausencias y tardanzas** usan un **catálogo de motivos** configurable por RRHH, más "Otro" con texto libre (siempre tratado como dato, nunca como código).
- Ausencias y tardanzas las registra **el colaborador** o **RRHH en nombre del colaborador**. En ese caso la auditoría guarda a ambos y el registro queda ya validado (Justificada o Injustificada, según elija RRHH). [Decidido]
- No se puede pedir **permiso** (por horas o de día) en un día no laborable del colaborador según su horario base ni en un feriado.
- Las **horas extra** deben estar **fuera** del horario de ese día o en un día no laborable o feriado.
- Motivo **obligatorio** al rechazar. El solicitante lo ve.
- **Plazo de los registros posteriores** (ausencia, tardanza, horas extra) [Propuesta, 2026-11-29]: hechos ya ocurridos, hasta 60 días atrás y nunca antes de la fecha de ingreso. Una ausencia abarca como máximo 31 días calendario y cuenta solo los días laborables no feriados. Una persona no puede tener dos incidencias el mismo día.
- **Minutos de tardanza** [Propuesta, 2026-11-29]: los calcula el servidor desde la entrada, menos lo que cubran los permisos por horas aprobados (al inicio o a mitad).
- **Horas extra** las registran colaborador y supervisor; RRHH no. [Propuesta, 2026-11-29]
- **Fechas anteriores al primer horario del departamento:** para estos registros rige ese primer horario (si no, un departamento recién creado no podría registrar nada pasado). [Propuesta, 2026-11-29]

### 6.2 Flujo y estados (vacaciones y permisos)

```
                  ┌── rechaza (motivo) ──▶ Rechazada
Pendiente ────────┤
supervisor        └── aprueba ──▶ Pendiente RRHH ──┬── aprueba ──▶ Aprobada
                                                    ├── rechaza (motivo) ──▶ Rechazada
                                                    └── (otra aprobación llenó el cupo) ──▶ Devuelta

Pendiente supervisor ── (otra aprobación llenó el cupo) ──▶ Devuelta
Devuelta ── el solicitante ajusta fechas y reenvía ──▶ Pendiente supervisor (o Pendiente RRHH si es supervisor)
Cualquier estado no final ── el solicitante cancela ──▶ Cancelada
Aprobada ── el solicitante o RRHH cancela, antes de la fecha de inicio ──▶ Cancelada (devuelve saldo y libera cupo)
```

- Las solicitudes del **supervisor** (y de departamentos sin supervisor) nacen en **Pendiente RRHH**. Las de RRHH nacen **Aprobadas** (autoaprobación auditada, aplicando igual las reglas de cupo y advirtiendo el saldo).
- **Goce de sueldo** (solo permisos): al aprobar, el supervisor marca **con goce** o **sin goce** (viene precargado según el tipo del catálogo); RRHH lo confirma o lo cambia en la aprobación final. [Decidido]

**Horas extra:** `Pendiente supervisor → (aprueba) → Pendiente RRHH → Confirmada`, o `Rechazada` (con motivo) en cualquiera de los dos niveles. Las de un supervisor van directo a RRHH. La app calcula sola el recargo de cada tramo (§6.6), y el supervisor y RRHH ven el desglose al aprobar. [Decidido]

**Ausencias y tardanzas:** `Registrada → Justificada | Injustificada` (lo decide RRHH). El supervisor las ve en su departamento pero no decide. [Decidido]

Nadie decide sobre un registro propio; lo que RRHH registra (también lo suyo) queda ya validado y auditado. Al confirmar unas horas extra se congelan las horas y los factores de cada tramo. Los topes del art. 36 cuentan lo ya confirmado de la semana, así que el exceso recae en lo que se confirma después. Al confirmar se vuelve a comprobar que las horas sigan fuera del horario (pudo cambiar un feriado o el horario). [Propuesta, 2026-11-29]

**Límites conocidos** [2026-11-29]: si la única persona de RRHH tiene un registro propio pendiente, el Admin debe dar el rol RRHH a otra para que lo decida; no hay historial de departamentos, así que un hecho anterior a una mudanza se registra con el departamento actual.

### 6.3 Cupos por departamento [Decidido]

Cada departamento tiene **dos límites independientes**, configurables por RRHH. El valor por defecto es **1** en un departamento nuevo.

- **Límite por día:** máximo de personas con **vacaciones o permiso de día completo** el mismo día.
- **Límite por hora:** máximo de personas con **permiso por horas** en la misma franja de 30 minutos.

Reglas:
1. **Solo ocupan cupo las solicitudes Aprobadas** (aprobación final de RRHH). Las pendientes no bloquean.
2. **Bloqueo para quien solicita:** en el calendario de solicitud, los días (o franjas) que ya alcanzaron el límite aparecen **bloqueados** y no se pueden elegir. Si un rango incluye un día lleno, hay que ajustar las fechas. El servidor rechaza cualquier solicitud que incluya un día o franja llenos.
3. **Devolución automática:** cuando RRHH aprueba una solicitud y con eso un día (o franja) llega a su límite, todas las demás solicitudes **pendientes** (Pendiente supervisor o Pendiente RRHH) del mismo departamento que incluyan ese día o franja pasan a **Devuelta**, con el mensaje: *"El día DD/MM/AAAA ya no está disponible en tu departamento. Ajusta las fechas y vuelve a enviarla."* Si la solicitud abarca varios días, se devuelve **completa**.
4. **Sin excepción:** RRHH no puede aprobar por encima del límite. El servidor lo impide.
5. **Orden de llegada:** en la bandeja de RRHH, las solicitudes que compiten por el mismo día se muestran ordenadas por fecha y hora de envío, para que RRHH decida con criterio.
6. **Aviso de total:** al aprobar, RRHH ve **cuántas personas del departamento quedarían fuera en total** ese día o franja, sumando las dos categorías. No bloquea; solo informa (los dos límites son independientes y juntos podrían dejar el departamento casi vacío).
7. La aprobación que llena el cupo y las devoluciones ocurren en **una sola transacción**, de modo que dos aprobaciones simultáneas no puedan superar el límite (bloqueo de fila o equivalente).
8. **Cancelar** una solicitud aprobada libera su cupo. Las solicitudes ya devueltas **no** vuelven solas a pendiente.
9. **El cupo solo se evalúa en días laborables** del departamento (según su horario base) que **no sean feriado**. Un sábado o un feriado dentro de un rango de vacaciones **descuenta saldo** (§6.4), pero no ocupa ni bloquea cupo, porque ese día nadie del departamento trabaja. [Decidido]
10. **Los dos contadores son totalmente independientes:** un permiso por horas no cuenta para el límite por día, y unas vacaciones o un permiso de día no cuentan para el límite por hora. Lo único que los cruza es el aviso de total de la regla 6. [Decidido]
11. **Bajar un límite:** si RRHH intenta poner un límite menor que las aprobaciones ya existentes en algún día o franja futuros, el servidor rechaza el cambio y muestra la lista de días en conflicto. Así el departamento nunca queda por encima del límite. [Decidido]
12. **Cada solicitud guarda el departamento** al que pertenecía al crearse, y su cupo se cuenta en ese departamento. [Decidido]

### 6.4 Horario base y feriados

- Cada departamento tiene un **horario base**: días laborables de la semana y hora de entrada y salida (ej.: lunes a viernes 08:00–17:00). Lo configura **RRHH**. [Decidido]
- El horario sirve para: validar que los permisos por horas caigan dentro de la jornada; calcular minutos de tardanza (respecto a la hora de entrada); validar que las horas extra caigan fuera de la jornada; calcular el valor de la hora en la planilla (§6.6).
- **Jornada para la planilla:** el horario base determina el tipo de jornada (diurna, mixta o nocturna, §6.6) y sus horas efectivas, que son salida − entrada − almuerzo. El almuerzo es configurable por departamento, 1 h por defecto. Si las horas efectivas superan el máximo legal del tipo de jornada, el servidor rechaza el horario. [Propuesta]
- **Feriados:** la app trae **precargados los feriados nacionales de fecha fija de Panamá** para 2026 y 2027: 1 ene, 9 ene, 1 may, 3 nov, 5 nov, 10 nov, 28 nov, 8 dic, 20 dic y 25 dic. **RRHH agrega el resto** (Carnaval lunes y martes, Viernes Santo, días decretados o puentes) y puede editar o desactivar cualquiera. [Decidido]
- Los feriados se muestran en el calendario. No se puede pedir permiso en un feriado.
- En **vacaciones** se descuentan **todos los días calendario** del rango, incluidos fines de semana y feriados (regla del PRD).

### 6.5 Saldo de vacaciones

- Se calcula desde la **fecha de ingreso**: **1 día por cada 11 días** transcurridos (≈ 30 días cada 11 meses, art. 54 del Código de Trabajo). La acumulación lleva decimales; las vacaciones se **piden y descuentan en días enteros**. [Decidido]
- Ausencias, tardanzas y permisos sin goce **no detienen** la acumulación. **No hay tope ni vencimiento.**
- `saldo = días_desde_ingreso / 11 − días_de_vacaciones_aprobadas + ajustes_manuales`
- El descuento ocurre cuando la solicitud queda **Aprobada**; si se cancela, los días vuelven.
- **Vacaciones adelantadas:** se permiten. Supervisor y RRHH ven la advertencia: *"Saldo actual: 8. Solicita: 15. Quedaría en −7."* Si se aprueba, el saldo queda negativo y se recupera con la acumulación futura.
- **Ajustes manuales** de saldo por RRHH (ej.: saldo inicial de un empleado antiguo), con **motivo obligatorio** y auditoría. Entra en esta entrega porque sin esto no se pueden cargar empleados existentes. [Propuesta]
- El colaborador ve: **disponibles**, **acumulados** (total ganado), **tomados** y **en trámite**.

### 6.6 Planilla quincenal [Decidido; ISR A confirmar]

> **Fuente vigente:** el anexo [2026-12-04-planilla-design.md](2026-12-04-planilla-design.md) completa y corrige esta sección; lo que lo contradiga queda reemplazado por el anexo.

Quincenas: **1–15** y **16–fin de mes**.

**Flujo:** RRHH genera la pre-planilla de una quincena (borrador que se puede recalcular cuantas veces quiera) → la revisa → la **cierra**. Una quincena cerrada **no cambia más**: guarda una copia de todos los valores usados. Al cerrarse, cada colaborador puede ver y **descargar su recibo en PDF**. Solo entran los registros **aprobados, confirmados o validados** antes del cierre.

**Días trabajados** [Decidido por Gabriel, 2026-11-26]: no se trabajan los 30 días del mes. Según el horario base del departamento, cada semana tiene 1 o 2 días libres:

| Días libres por semana (según el horario base) | Días trabajados al mes | Días trabajados por quincena |
|---|---|---|
| 1 (trabaja 6 días) | 26 | 13 |
| 2 (trabaja 5 días) | 22 | 11 |

**Valores base** (configurables):
- `valor_día = salario_mensual / días_trabajados_al_mes` (26 o 22).
- `valor_hora = valor_día / horas_de_la_jornada`, donde las horas de la jornada son **8** si es diurna, **7.5** si es mixta y **7** si es nocturna. Así, por la equivalencia del art. 31, 7 h nocturnas o 7.5 h mixtas se pagan igual que 8 h diurnas.

**Ingresos:**
- **Salario ordinario** = (días_trabajados_por_quincena − días laborables de vacaciones dentro de la quincena) × valor_día. La quincena siempre cuenta como 13 días (o 11).
- **Vacaciones pagadas** = días **laborables** (según el horario base, sin feriados) de vacaciones aprobadas que caen dentro de la quincena × valor_día (línea aparte en el recibo). [Propuesta]
- **Horas extra** = Σ (horas confirmadas × valor_hora × (1 + recargo del tipo)).

**Horas extra según el Código de Trabajo de Panamá** (fuente: arts. 30, 31, 33 y 36, aportados por Gabriel). La app **calcula el recargo sola**, hora por hora. El supervisor y RRHH revisan el desglose y aprueban, pero no eligen el tipo. Todos los porcentajes y horarios son **configurables por RRHH**. [Decidido]

*Tipo de jornada del departamento* (se deduce del horario base, arts. 30 y 31):
- **Período diurno:** de 06:00 a 18:00. **Período nocturno:** de 18:00 a 06:00.
- **Diurna:** toda la jornada en período diurno. Máximo 8 h diarias / 48 h semanales.
- **Mixta:** incluye hasta 3 h en período nocturno. Máximo 7.5 h / 45 h. Es "iniciada de día" o "iniciada de noche" según la hora de entrada.
- **Nocturna:** más de 3 h en período nocturno. Máximo 7 h / 42 h.

*Recargo de cada hora extra* (art. 33), según la jornada que se prolonga:

| Jornada que se prolonga | Hora extra en período diurno | Hora extra en período nocturno |
|---|---|---|
| Diurna | 25 % (×1.25) | 50 % (×1.50) |
| Mixta iniciada de día | 50 % (×1.50) | 50 % (×1.50) |
| Nocturna, o mixta iniciada de noche | 75 % (×1.75) | 75 % (×1.75) |

*Tope legal* (art. 36): máximo **3 h extra al día** y **9 h a la semana** (lunes a domingo). Cada hora que pase de cualquiera de los dos topes lleva un **recargo adicional del 75 %**: `valor_hora × factor_art33 × 1.75`. [Confirmado por Gabriel, 2026-11-26] No hay un escalón mayor después de 4 h: la búsqueda en fuentes públicas no encontró ninguno; queda como pregunta para el profesor (#10). La app **permite** registrarlas (ocurrieron y hay que pagarlas), pero muestra una advertencia al supervisor y a RRHH.

*Domingo, día de descanso y feriado*: si la hora extra cae en domingo o día no laborable del departamento, se suma un **50 %**; si cae en feriado, un **150 %**. [Confirmado por Gabriel, 2026-11-26] Un sábado entra como día de descanso cuando el horario base del departamento no lo tiene como laborable (empresas de 5 días). Cómo se combina con el art. 33: `valor_hora × factor_art33 × (1 + recargo_del_día)`.

*Cruce de medianoche* [Decidido]: un registro de horas extra **sí puede cruzar la medianoche**. La app lo parte por horas y aplica a cada tramo el período (diurno o nocturno) y el tipo de día que le corresponde. Ejemplo: si el tramo después de las 00:00 cae en feriado, ese tramo lleva el recargo de feriado. Para la planilla, cada tramo cuenta en la fecha en que ocurrió.

*Desglose:* el supervisor, RRHH y el recibo ven cada tramo con sus horas, su factor y su monto, para poder explicarlo en la sustentación.

**Descuentos:**
- **Ausencia injustificada** = días × valor_día.
- **Tardanza injustificada** = minutos × valor_hora / 60.
- **Permiso sin goce** = horas × valor_hora (permiso por horas) o días × valor_día (permiso de día).

**Deducciones de ley** (porcentajes configurables):
- `base_gravable = ingresos − descuentos`
- **CSS** (parte del empleado) = 9.75 % × base_gravable.
- **Seguro Educativo** (parte del empleado) = 1.25 % × base_gravable.
- **ISR** **[A confirmar]**: renta anual proyectada = `salario_mensual × 13`. Impuesto anual según la tabla. Retención de la quincena = impuesto anual / 26.

| Renta anual gravable | Impuesto |
|---|---|
| Hasta B/. 11,000 | 0 |
| De B/. 11,000 a B/. 50,000 | 15 % sobre el excedente de 11,000 |
| Más de B/. 50,000 | B/. 5,850 + 25 % sobre el excedente de 50,000 |

- **Neto** = base_gravable − CSS − SE − ISR.
- Montos en **decimal exacto** (nunca coma flotante); redondeo a 2 decimales en cada línea del recibo (mitad hacia arriba). [Propuesta]
**Reglas de cálculo de la quincena** [Decidido]:
- Toda quincena vale **13 días trabajados** (o **11** si el departamento descansa 2 días por semana), aunque el calendario de esa quincena tenga uno más o uno menos: el salario de la quincena es siempre `salario_mensual / 2`. Para pagar, las vacaciones dentro de la quincena se cuentan en **días laborables** según el horario base, con un **tope de 13 (u 11)**. Así `salario ordinario + vacaciones pagadas` siempre suma `salario_mensual / 2`. Los feriados y días de descanso no cambian nada: están pagados dentro del salario. (El **saldo** de vacaciones sigue descontando días calendario, §6.4.)
- Cada registro entra en la quincena **en la que ocurrió el hecho**: la fecha de la hora extra, de la ausencia, de la tardanza o de cada día de vacaciones o permiso. Una vacación que cruza dos quincenas se **parte por días**.
- **Registros tardíos:** si un registro queda aprobado, confirmado o validado después de cerrar la quincena a la que pertenece, entra en la **siguiente quincena abierta** como línea "Ajuste de quincena anterior", indicando la quincena original. Nada queda sin pagar ni sin descontar.
- **Quién entra:** usuarios **activos** con rol Colaborador, Supervisor o RRHH. Gerencia y Admin no entran. La planilla no se puede cerrar si alguien que debe entrar no tiene salario: se muestra la lista de quién falta.
- **Salario usado:** el que tiene el empleado al generar o recalcular el borrador. Al cerrar, queda copiado en la quincena; los cambios posteriores solo afectan a las quincenas siguientes.

- **Trazabilidad:** cada línea de la planilla guarda qué registros la originaron (ej.: "Horas extra: 3 registros, 6.5 h"), para poder explicarla en la sustentación.
- **Recibo PDF:** empresa, colaborador (nombre, cédula, departamento), quincena, ingresos, descuentos, deducciones, neto y saldo de vacaciones al cierre.

### 6.7 Casos borde [Decidido]

- **Permiso de día completo en un rango con días no laborables o feriados:** esos días se saltan. No cuentan como permiso, no ocupan cupo y, si es sin goce, no se descuentan.
- **Ausencia o tardanza en un día con vacaciones o permiso de día aprobados:** el servidor la rechaza, porque ya está cubierta. Una tardanza en un día con permiso por horas aprobado al inicio de la jornada también se rechaza si queda dentro del permiso.
- **Al revés también:** no se puede pedir ni aprobar una solicitud sobre un día con ausencia o tardanza registrada (ni un permiso por horas que se cruce con los minutos de la tardanza), para no pagar o descontar dos veces. [Propuesta, 2026-11-29]
- **Cambio del horario base:** se aplica desde la fecha del cambio. Los registros ya aprobados no se tocan.
- **Cambio de departamento de una persona:** sus solicitudes **pendientes** pasan a **Devuelta**, con el aviso "Cambiaste de departamento; vuelve a enviarla". Las **aprobadas** siguen contando en el departamento original (regla 12 de §6.3).
- **Cambio de supervisor de un departamento:** la bandeja se calcula por departamento, así que las solicitudes en "Pendiente supervisor" pasan a la bandeja del nuevo supervisor. No hay que mover nada.

### 6.8 Auditoría [Decidido]

- Se registra **todo movimiento de toda persona**: inicio de sesión (exitoso o fallido), creación y cambio de usuarios, cada cambio de estado de cada registro, ajustes de saldo, cambios de configuración (límites, horario, feriados, catálogos, recargos) y generación y cierre de planilla.
- Cada registro guarda: quién, a nombre de quién (si RRHH registra por otro), qué acción, sobre qué registro, cuándo, desde qué IP, valor anterior y valor nuevo.
- **Solo se agregan registros.** No hay pantalla ni endpoint para editar o borrar. El usuario de base de datos de la API no tiene permiso de `UPDATE` ni `DELETE` sobre la tabla de auditoría. [Propuesta]
- RRHH y Admin pueden **consultar** la auditoría con filtros por persona, fecha y tipo. **RRHH no ve los eventos del Admin** (los que hizo, los hechos a su nombre ni los cambios a su usuario); el Admin lo ve todo. [Decidido por Gabriel, 2026-12-05; detalle en el [contrato de la rebanada 7](../plans/2026-12-05-contrato-api-gerencia.md)]

## 7. Pantallas (web)

Referencia visual: las pantallas de **escritorio** de Stitch y su sistema de diseño (Plus Jakarta Sans; azul `#1B365D`, esmeralda `#00A896`; tarjetas tipo bento). Navegación con **barra superior y menús desplegables**, como en el paquete proy-topicos de Stitch. [Propuesta] El menú muestra solo lo que el rol puede usar.

| Pantalla | Roles | Referencia Stitch |
|---|---|---|
| Inicio de sesión (+ cambio obligatorio de contraseña en el primer ingreso) | Todos | Acceso Corporativo (sin selector de rol ni biometría) |
| Mi portal: saldo, historial, acciones rápidas | Colaborador, Supervisor, RRHH | Portal de Días y Balance – Escritorio |
| Solicitar vacaciones / permiso (calendario con días y franjas bloqueados, aviso de saldo negativo) | Colaborador, Supervisor, RRHH | Solicitar Días Libres – Escritorio |
| Reportar ausencia / tardanza | Colaborador, Supervisor, RRHH (también en nombre de otro) | Reportar Tardanzas y Faltas – Escritorio |
| Registrar horas extra | Colaborador, Supervisor | (nueva; mismo estilo) |
| Calendario (mes y semana; color por tipo: vacaciones, permiso, ausencia, tardanza, horas extra, feriado) | Todos menos Admin | Calendario del Portal |
| Bandeja de aprobación del supervisor | Supervisor | Panel RRHH & Aprobaciones (adaptado) |
| Bandeja de aprobación final RRHH (orden de llegada, total de personas fuera, saldo) | RRHH | Panel RRHH & Aprobaciones – Escritorio (sin botón de excepción) |
| Validar ausencias y tardanzas | RRHH | Panel RRHH (incidencias) |
| Departamentos, supervisor, límites y horario base | RRHH | Configuración de Áreas y Límites – Escritorio (sin umbral de 4 h ni Excel) |
| Feriados y catálogos (tipos de permiso, motivos, recargos) | RRHH | (nueva; mismo estilo) |
| Empleados: datos laborales y ajustes de saldo | RRHH | (nueva) |
| Planilla quincenal: generar, revisar, cerrar | RRHH | Pre-nómina Quincenal – Web (sin ACH ni CSV) |
| Mis recibos (ver y descargar PDF) | Colaborador, Supervisor, RRHH | Recibo Digital de Pago (sin QR ni MITRADEL) |
| Panel de Gerencia | Gerencia, RRHH | Centro de Reportes (estilo: tarjetas, filtros, tablas) |
| Usuarios (crear, editar, desactivar, desbloquear; contraseña temporal según rol) | Admin; RRHH, sin ver al Admin ni manejar el rol RRHH | (nueva; mismo estilo) |
| Auditoría (consulta con filtros) | RRHH, Admin | Seguridad y Logs (solo la tabla de eventos) |

**Calendario por rol:** el colaborador ve su departamento; el supervisor, su departamento; RRHH y Gerencia, toda la empresa, con filtro por departamento.

Reglas del calendario [Decidido por Gabriel, 2026-11-29]:
- **Solo aprobadas:** el calendario responde "quién está fuera"; las pendientes siguen en *Mis solicitudes* y en las bandejas.
- **Privacidad del motivo:** los compañeros y Gerencia ven *Permiso*, sin el motivo. El motivo (tipo de permiso) lo ven la propia persona, su supervisor asignado al departamento (tener el rol Supervisor no basta) y RRHH. El comentario y el goce de sueldo no salen para nadie. La privacidad la aplica la API, no solo la web.
- **Vacaciones** se pintan todos los días calendario del rango, también fines de semana y feriados, porque así se descuentan (§6.4). Los permisos, solo en los días que ocupan cupo.
- **Admin** no tiene calendario: no pide ni aprueba días.
- **Ausencias, tardanzas y horas extra:** aparecen cuando RRHH las validó o confirmó. Los compañeros ven *Ausencia*, sin motivo ni decisión; las tardanzas y horas extra solo las ven la propia persona, su supervisor asignado, RRHH y Gerencia. [Decidido por Gabriel, 2026-11-29]

## 8. Panel de Gerencia [Decidido]

Lo ven **Gerencia y RRHH** [Decidido por Gabriel, 2026-12-05]. Solo lectura, con filtro por departamento y período (mes y año); el período solo mueve el ranking y las horas extra, lo demás es el estado de hoy:
- **Hoy:** personas fuera por departamento, separadas en vacaciones, permisos, ausencias.
- **Ranking por persona:** ausencias (justificadas e injustificadas), tardanzas (cantidad y minutos) y horas de permiso. Ordenado de mayor a menor, para detectar "quién lleva muchas ausencias".
- **Horas extra** por departamento (horas y monto pagado en quincenas cerradas).
- **Saldos:** personas con más de 30 días acumulados y personas con saldo negativo.
- **Solicitudes pendientes** y cuántas llevan más de 2 días sin respuesta.
- Reglas de cálculo (ausencias en días, solo registros decididos, "más de 2 días" = más de 48 horas, horas extra por el departamento guardado en el recibo; las horas de ajustes tardíos no suman, su monto sí) en el [contrato de la rebanada 7](../plans/2026-12-05-contrato-api-gerencia.md).

## 9. Autenticación y seguridad

- **Usuarios:** los crean el **Admin** y **RRHH** (RRHH solo con rol colaborador, supervisor o gerencia) con nombre, apellido, cédula, correo, rol, departamento, fecha de ingreso, salario mensual y contraseña inicial. RRHH puede editar la fecha de ingreso y el salario, menos los propios. [Decidido por Gabriel, 2026-11-29; antes solo creaba el Admin]
- **Contraseñas:** hash **Argon2id**; cambio obligatorio en el primer ingreso; mínimo 10 caracteres. [Propuesta]
- **Bloqueo:** tras **5 intentos fallidos** el usuario queda bloqueado; lo desbloquea **RRHH** o el **Admin**. Límite de peticiones por IP en el login. **El Admin no se bloquea** por intentos fallidos (si no, nadie podría desbloquearlo); sus intentos fallidos se auditan igual y lo frena el límite por IP. [Decidido por Gabriel, 2026-11-27]
- **Contraseña temporal** [Decidido por Gabriel, 2026-11-27]: no hay recuperación de contraseña por correo (no hay mensajería todavía). Si alguien olvida su contraseña, **RRHH** le pone una contraseña temporal (a colaborador, supervisor o gerencia); la de **RRHH** solo la puede poner el **Admin**. La contraseña temporal obliga a cambiarla en el siguiente ingreso, desbloquea al usuario y cierra sus sesiones; se audita sin guardar la contraseña.
- **Sesión:** sesión del lado del servidor, guardada en la base de datos y enviada en una cookie `HttpOnly`, `Secure` y `SameSite=Strict`. Vence a las 8 horas de inactividad y cerrar sesión la invalida. La API exige además un encabezado propio en las peticiones que modifican datos (defensa contra CSRF). [Propuesta]
- **Autorización** en el servidor, en cada endpoint, por rol **y** por pertenencia (un supervisor solo ve y aprueba a su departamento; un colaborador solo ve lo suyo). Nunca se confía en identificadores enviados por la pantalla para decidir permisos.
- **Validación de todas las reglas de §6 en el servidor.**
- **Consultas SQL** solo parametrizadas (SQLx); prohibido armar SQL concatenando texto del usuario.
- **Texto libre** (motivos, "Otro"): se guarda y se muestra como dato, con largo máximo (300 caracteres).
- **Encabezados de seguridad** en nginx (CSP, `X-Content-Type-Options`, `Referrer-Policy`, `frame-ancestors 'none'`).
- **Dependencias:** `cargo deny check` (licencias, orígenes y alertas de seguridad de RustSec) sin hallazgos antes de cada entrega.
- **Secretos:** solo en `.env` (existe `.env.example` sin valores reales).

## 10. Arquitectura [Decidido el enfoque; detalles Propuesta]

```
navegador ──▶ web (nginx)
               ├─ /        → archivos de Flutter web
               └─ /api/*   → api (Rust, Axum + SQLx + Tokio) ──▶ mariadb (MariaDB 11.4)
```

- `docker compose` con 3 servicios: `mariadb`, `api`, `web`. Un solo comando levanta todo.
- **Mismo origen** para la web y la API → sin CORS; la cookie de sesión funciona sin exponer tokens a JavaScript.
- **Migraciones** de base de datos versionadas, con SQLx. Se aplican al arrancar la api o con un comando.
- **Datos de demostración** (seed) para la sustentación: un usuario por rol, 3 o 4 departamentos con supervisor, empleados con fechas de ingreso variadas, feriados y una quincena con registros para mostrar la planilla. Se cargan con un comando aparte, nunca automáticamente.
- **Lógica de negocio** (cupos, saldo, planilla, transiciones de estado) en módulos de Rust **puros**, separados del acceso a datos y de HTTP, para probarlos con pruebas unitarias sin base de datos.

## 11. Pruebas

- **Pruebas unitarias en Rust** para toda regla de §6: cupos y devolución automática, bloqueo de días y franjas, transiciones de estado válidas e inválidas, saldo (incluido el negativo), horario y feriados, y **planilla con casos calculados a mano** (cada fórmula de §6.6 con al menos un ejemplo numérico).
- **Pruebas de integración** de la API contra MariaDB en Docker: el flujo completo de cada tipo de registro, autorización (un rol no puede usar lo de otro; un supervisor no ve otro departamento), la carrera de dos aprobaciones simultáneas sobre el último cupo y la inmutabilidad de la auditoría.
- **Pruebas de widgets en Flutter** para las pantallas clave: solicitud con día bloqueado, bandeja de aprobación y planilla.
- Desarrollo guiado por pruebas: primero la prueba, después el código.

## 12. Orden de construcción (rebanadas completas)

Cada rebanada incluye base de datos, API, pantalla y pruebas, y deja algo demostrable. La auditoría se construye en la rebanada 0 y cada rebanada siguiente registra sus acciones.

0. **Base:** docker compose, esqueleto de api y web, migraciones, auditoría, login, sesión, cambio de contraseña, gestión de usuarios (Admin).
1. **Organización:** departamentos, supervisor, límites, horario base, feriados precargados y de RRHH, catálogos.
2. **Solicitudes:** vacaciones y permisos (por horas y de día), flujo de dos niveles, cupos, bloqueo, devolución automática, cancelación.
3. **Saldo de vacaciones:** cálculo, advertencia de saldo negativo, ajustes manuales, "Mi portal".
4. **Calendario** por rol.
5. **Ausencias, tardanzas y horas extra** con sus flujos.
6. **Planilla quincenal** y recibo PDF.
7. **Panel de Gerencia** y consulta de auditoría.
8. **Datos de demostración**, pulido visual y ensayo del recorrido de la sustentación.

Si el tiempo se aprieta, se recorta desde el final (7 antes que 6, etc.), nunca a mitad de una rebanada.

## 13. Lo que queda a criterio del equipo técnico

- Estructura de carpetas y módulos, y esquema exacto de la base de datos (respetando §6, §9 y §10).
- Manejo de estado y navegación en Flutter.
- Biblioteca y lugar donde se genera el PDF (backend o frontend), siempre que el recibo salga de los valores guardados de la quincena cerrada.
- Formato exacto de la API (REST + JSON), códigos de error y paginación.
- Detalles visuales que Stitch no cubra, siguiendo su sistema de diseño.
