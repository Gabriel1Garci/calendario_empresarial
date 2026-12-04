# Rebanada 5 — Ausencias, tardanzas y horas extra: Plan de implementación

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Las personas registran ausencias, tardanzas y horas extra; RRHH valida las primeras, y las horas extra pasan por supervisor y RRHH con su desglose por tramos según el Código de Trabajo.

**Architecture:** Dos módulos nuevos con las capas de siempre (rutas → servicio → repo, reglas puras aparte): `api/src/incidencias/` (ausencias y tardanzas) y la parte con base de datos de `api/src/horas_extra/`, que ya tiene el cálculo puro. El calendario suma dos fuentes de eventos sin cambiar las que tiene. En Flutter: `app/lib/incidencias/`, `app/lib/horas_extra/` y pestañas en *Aprobaciones*.

**Tech Stack:** el de las rebanadas 0–4. **No se agrega ninguna dependencia.** Migración nueva: `0005_incidencias_y_horas_extra.sql`.

**Spec:** [diseño](../specs/2026-11-26-gestio-libre-design.md) §5, §6.1, §6.2, §6.6, §6.7, §7. Issue: #6. Referencia visual: Stitch, "Reportar Tardanzas y Faltas – Escritorio" (formulario a la izquierda, panel informativo a la derecha, historial debajo). Sin adjuntos, sin regla del 70 %, sin plazos de 48 h ni exportación: son datos de ejemplo o quedan fuera de la entrega.

## Global Constraints

- Siguen vigentes las de las rebanadas [0](2026-11-26-rebanada-0-base.md) a [4](2026-11-29-rebanada-4-calendario.md): español, identificadores sin tildes, patrón nombrado en la cabecera de cada archivo, comentario de una línea en cada función pública, SQL solo con `.bind()`, errores `{"error","mensaje"}`, Rust compilado y probado dentro de Docker, "hoy" con `fechas::hoy_en_panama()`.
- Textos libres: máximo 300 caracteres, con `validacion::validar_texto`.
- **Orden de bloqueo:** usuario (id ascendente) → departamento → registro. No usar `DELETE` que pueda no encontrar filas.
- Decimal exacto (`rust_decimal`), nunca coma flotante. En JSON, los decimales van como texto.
- `horas_extra.inicio` y `fin`, y las horas de los tramos, son **hora local de Panamá**; `creado_en`/`actualizado_en`, UTC.
- **La privacidad la aplica la API.** Lo que no se puede ver responde 404, no 403, cuando depende de la pertenencia.
- Cada cambio de estado se audita en la misma transacción; si RRHH registra por otra persona, `en_nombre_de` guarda a esa persona.
- Esquinas rectas y nada exclusivo del navegador. Widgets: `package:material_ui/material_ui.dart`.
- Rama `rebanada-5-ausencias-horas-extra`; un commit por tarea y `git push` después de cada commit. **Sonnet programa y prueba; Opus revisa el diff y la evidencia antes de cada commit.**

## Review Focus

1. **Una ausencia y unas vacaciones pedidas para el mismo día, cualquiera sea el orden:** nunca quedan las dos (si no, la planilla paga y descuenta el mismo día). Incluye dos peticiones simultáneas. → Tareas 1 y 3.
2. **RRHH confirma a la vez dos registros de horas extra de la misma persona y semana:** el tope de 3 h/9 h cuenta ambos. → Tarea 2.
3. **Una tardanza con permiso por horas al inicio:** no se descuentan minutos ya cubiertos por el permiso. → Tarea 1.
4. **Quien tiene registros pendientes y pasa a RRHH o a supervisor:** no puede decidir lo suyo, y el registro no queda atascado sin nadie que lo decida. → Tareas 1 y 2.
5. **Un compañero consulta el calendario:** no recibe tardanzas ni horas extra ajenas, ni motivos, ni si la ausencia fue justificada. → Tarea 3.

## Decisiones de este plan (para que Gabriel las revise)

Confirmadas por Gabriel el 2026-11-29: hacer toda la #6 seguida y parar con el PR sin fusionar; en el calendario los compañeros ven *Ausencia* (sin motivo), y las tardanzas y horas extra solo la propia persona, su supervisor asignado, RRHH y Gerencia.

- **Plazo:** se registran hechos ya ocurridos, hasta **60 días atrás** y nunca antes de la fecha de ingreso. Una ausencia abarca como máximo **31 días calendario**.
- **Días de una ausencia:** solo los laborables y no feriados según el horario vigente en cada fecha; se guardan al registrar, así un cambio posterior de horario no los altera (§6.7). Un rango sin ningún día laborable se rechaza.
- **Minutos de tardanza:** los calcula el servidor desde la hora de entrada. Si hay permisos por horas aprobados que empiezan en la entrada, se cuenta desde que terminan; si la llegada cae dentro de ellos, se rechaza.
- **RRHH registra ya validado**, también lo propio (§5: lo de RRHH se autoaprueba con auditoría). No hay cancelar ni cambiar una decisión: el diseño no lo tiene.
- **Motivo:** uno del catálogo activo **o** "Otro" con texto obligatorio. El comentario es opcional.
- **Horas extra:** las registran colaborador y supervisor (§7); RRHH no. El registro conserva el departamento en el que ocurrió aunque la persona se mude.
- **Desglose:** pendiente → se calcula al consultar con los recargos vigentes; al confirmar se **congelan** horas y factores por tramo. El monto se muestra con el salario actual (la planilla usará el suyo) y es `null` si la persona no tiene salario.
- **Topes del art. 36:** cuentan las horas ya confirmadas de la semana; el exceso recae en lo que se confirma después.
- **Vacaciones o permiso de día pendientes sobre un día con ausencia:** RRHH no los puede aprobar (409 `ausencia_registrada`); tampoco se pueden pedir.
- **Calendario:** solo lo ya decidido (ausencias y tardanzas validadas, horas extra confirmadas), igual que las solicitudes aprobadas.

---

## Estructura de archivos

```
api/migrations/0005_incidencias_y_horas_extra.sql
api/src/fechas.rs                                  (modificar) ahora_en_panama
api/src/incidencias/{mod,reglas,modelo,repo,servicio,presentacion,rutas}.rs
api/src/horas_extra/{reglas,modelo,repo,servicio,presentacion,rutas}.rs   (calculo, jornada y recargos no cambian)
api/src/solicitudes/{servicio,aprobaciones}.rs     (modificar) 409 ausencia_registrada
api/src/calendario/{modelo,reglas,repo,servicio}.rs (modificar) dos fuentes nuevas
api/src/{lib,app}.rs                               (modificar)
api/tests/{incidencias,horas_extra}.rs, api/tests/calendario.rs (modificar), api/tests/comun/registros.rs
app/lib/incidencias/{incidencias_api,mis_incidencias,formulario_incidencia,pantalla_incidencias,tabla_incidencias,bandeja_incidencias}.dart
app/lib/horas_extra/{horas_extra_api,mis_horas_extra,formulario_horas_extra,pantalla_horas_extra,dialogo_desglose,bandeja_horas_extra}.dart
app/lib/solicitudes/pantalla_aprobaciones.dart     (modificar) pestañas
app/lib/{navegacion,usuarios,calendario}/…          (modificar)
QA/pruebas/09-ausencias-y-horas-extra.spec.ts, QA/ayudas/{pantallas,entorno,fechas,api}.ts
```

---

### Task 1: API de ausencias y tardanzas

**Files:** Create la migración, `api/src/incidencias/*.rs`, `api/tests/incidencias.rs`, `api/tests/comun/registros.rs`; Modify `api/src/{lib,app,fechas}.rs`, `api/src/solicitudes/{servicio,aprobaciones}.rs`.

**Migración 0005** (las cuatro tablas, para no tener dos migraciones en la rebanada):
- `incidencias`: `persona_id`, `departamento_id`, `tipo ENUM('ausencia','tardanza')`, `fecha_inicio`, `fecha_fin`, `hora_llegada TIME NULL`, `minutos SMALLINT UNSIGNED NULL`, `motivo_id NULL` → `motivos_incidencia`, `motivo_otro VARCHAR(300) NULL`, `comentario VARCHAR(300) NULL`, `estado ENUM('registrada','justificada','injustificada')`, `registrada_por`, `decidida_por NULL`, `creado_en`, `actualizado_en`.
- `dias_incidencia`: `incidencia_id` (FK), `persona_id` (FK), `fecha`, `UNIQUE (persona_id, fecha)`: la base de datos impide dos incidencias el mismo día.
- `horas_extra`: `persona_id`, `departamento_id`, `inicio DATETIME`, `fin DATETIME`, `comentario NULL`, `estado ENUM('pendiente_supervisor','pendiente_rrhh','confirmada','rechazada')`, `motivo_rechazo NULL`, `decidida_supervisor_por NULL`, `decidida_rrhh_por NULL`, `creado_en`, `actualizado_en`.
- `tramos_horas_extra`: `horas_extra_id`, `fecha`, `inicio DATETIME`, `fin DATETIME`, `horas DECIMAL(5,2)`, `periodo ENUM('diurno','nocturno')`, `tipo_dia ENUM('laborable','descanso','feriado')`, `factor_art33 DECIMAL(8,4)`, `recargo_dia DECIMAL(8,4)`, `excede_tope BOOL`, `factor_total DECIMAL(16,8)`.
- Índices por persona y estado, y por departamento y estado.

**Interfaces (produce):**
- `fechas::ahora_en_panama() -> NaiveDateTime` (sin segundos).
- `POST /api/incidencias` (colaborador, supervisor, rrhh): `{tipo, fecha_inicio, fecha_fin?, hora_llegada?, motivo_id?, motivo_otro?, comentario?, persona_id?, decision?}` → 201 `Incidencia`. `persona_id` y `decision` (`justificada`|`injustificada`) solo los acepta RRHH; para RRHH `decision` es obligatoria y sin `persona_id` es lo suyo.
- `GET /api/incidencias/mias` · `GET /api/incidencias/departamento` (supervisor; las del departamento que lidera, sin las suyas, solo lectura) · `GET /api/incidencias/pendientes` (rrhh; por orden de llegada). Las dos primeras, de la más reciente a la más antigua, máximo 200.
- `POST /api/incidencias/{id}/decidir` (rrhh): `{decision}`.
- `Incidencia`: `{id, tipo, persona:{id,nombre_completo}, departamento:{id,nombre}, fecha_inicio, fecha_fin, dias:["AAAA-MM-DD"], hora_llegada:"09:30"|null, minutos|null, motivo:"Enfermedad", comentario, estado, registrada_por:{id,nombre_completo}, creada_en}`. `motivo` es el nombre del catálogo o el texto de "Otro".
- Códigos: 400 `fecha_futura`, `fecha_muy_antigua`, `antes_del_ingreso`, `rango_invalido`, `sin_dias_laborables`, `dia_no_laborable` (tardanza), `hora_llegada_invalida`, `motivo_obligatorio` (ninguno o ambos), `motivo_invalido`, `decision_obligatoria`, `sin_departamento`, `sin_horario`; 403 `solo_rrhh` si otro rol manda `persona_id` o `decision`; 404 si la persona no existe, está inactiva o es Gerencia o Admin; 409 `dia_ya_cubierto`, `incidencia_duplicada`, `transicion_invalida`, `registro_propio` (decidir lo propio).
- `incidencias::reglas` (puras):
  - `validar_periodo(inicio, fin, hoy, ingreso: Option<NaiveDate>) -> Result<(), ErrorApi>`
  - `minutos_de_tardanza(fecha: NaiveDate, entrada: NaiveTime, salida: NaiveTime, llegada: NaiveTime, permisos: &[(NaiveTime, NaiveTime)], ahora: NaiveDateTime) -> Result<u32, ErrorApi>` (turnos que cruzan medianoche incluidos; la llegada debe caer dentro del turno y no ser futura)
  - `enum EstadoIncidencia`, `enum Decision`, `siguiente_estado(actual, decision) -> Result<EstadoIncidencia, ErrorApi>`
- `incidencias::repo::ausencias_de_persona_entre(conexion, persona_id, desde, hasta) -> Result<Vec<NaiveDate>, ErrorApi>`; la usan `solicitudes` al crear, reenviar y aprobar (`aprobar_en_transaccion`): vacaciones compara todos los días del rango; permiso de día, sus días de cupo. 409 `ausencia_registrada`. Registrar toma la fila del usuario `FOR UPDATE`, y la aprobación la toma compartida, así que no pueden cruzarse.
- `dia_ya_cubierto` para una ausencia: vacaciones **aprobadas** que incluyan el día, o permiso de día aprobado con cupo ese día.
- `tests/comun/registros.rs`: ayudantes de fecha (`ultimo_dia_laborable() -> NaiveDate` de lunes a viernes, no feriado, anterior a hoy) y `registrar_ausencia`, `registrar_tardanza`.

- [x] **Step 1: Pruebas unitarias** en `reglas.rs`: `periodo_valido_y_sus_limites` (hoy pasa, mañana no; 60 días pasa, 61 no; 31 días pasa, 32 no; fin < inicio; antes del ingreso), `minutos_desde_la_entrada` (08:00–17:00, llega 09:30 → 90), `puntual_o_antes_se_rechaza`, `llegada_despues_de_la_salida_se_rechaza`, `turno_nocturno_cruza_medianoche` (22:00–05:00, llega 00:30 → 150), `permiso_al_inicio_descuenta` (permiso 08:00–09:00, llega 09:30 → 30), `permisos_encadenados_al_inicio` (08–09 y 09–10, llega 10:30 → 30), `permiso_a_media_manana_no_cambia_nada`, `llegada_dentro_del_permiso_se_rechaza`, `llegada_futura_se_rechaza`, `solo_se_decide_lo_registrado`.
- [x] **Step 2: Pruebas de integración** en `api/tests/incidencias.rs`: `colaborador_registra_ausencia_y_rrhh_la_justifica`, `rrhh_marca_injustificada`, `ausencia_salta_fines_de_semana_y_feriados`, `rrhh_registra_en_nombre_y_queda_validada` (auditoría con ambos), `rrhh_registra_lo_propio_validado`, `otro_rol_no_registra_por_otra_persona` (403), `rrhh_no_registra_a_gerencia_admin_ni_inactivos`, `colaborador_no_decide` y `supervisor_no_decide` (403), `decidir_dos_veces_da_409`, `quien_pasa_a_rrhh_no_decide_lo_propio`, `ausencia_en_vacaciones_o_permiso_de_dia_da_409`, `vacaciones_pendientes_sobre_una_ausencia_no_se_aprueban`, `no_se_piden_vacaciones_sobre_una_ausencia` (con la ausencia de hoy si hoy es laborable; si no, insertándola en la tabla), `ausencia_y_aprobacion_a_la_vez_nunca_quedan_las_dos` (concurrencia), `dos_incidencias_el_mismo_dia_da_409` y `dos_a_la_vez_solo_entra_una`, `tardanza_calcula_minutos`, `tardanza_dentro_de_permiso_por_horas_da_409`, `tardanza_en_dia_no_laborable`, `supervisor_ve_solo_su_departamento`, `mias_solo_trae_las_propias`, `pendientes_solo_rrhh`, `motivo_del_catalogo_o_texto` (ninguno, ambos, inactivo, "Otro" de 301 caracteres, texto con `<script>` guardado tal cual), `gerencia_y_admin_no_registran`, `sin_sesion_401`.
- [x] **Step 3: Ver que fallan. Step 4: Implementar. Step 5: `cargo test` completo y clippy sin avisos.**
- [x] **Step 6: Commit** — `feat(api): ausencias y tardanzas con validación de RRHH`.

### Task 2: API de horas extra

**Files:** Create `api/src/horas_extra/{reglas,modelo,repo,servicio,presentacion,rutas}.rs`, `api/tests/horas_extra.rs`; Modify `api/src/horas_extra/mod.rs`, `api/src/{lib,app}.rs`, `api/tests/comun/registros.rs`.

**Interfaces (produce):**
- `POST /api/horas-extra` (colaborador, supervisor): `{inicio:"2026-11-27T17:00", fin:"2026-11-27T20:00", comentario?}` → 201. Nace `pendiente_supervisor`; si es supervisor o el departamento no tiene, `pendiente_rrhh`.
- `GET /api/horas-extra/mias`, `/bandeja-supervisor`, `/bandeja-rrhh` (esta incluye las `pendiente_supervisor` de departamentos sin supervisor o cuyo supervisor es la propia persona, como en solicitudes).
- `POST /api/horas-extra/{id}/aprobar-supervisor`, `/{id}/confirmar` (rrhh), `/{id}/rechazar` (`{motivo}`, supervisor o rrhh).
- `HorasExtra`: `{id, persona, departamento, inicio, fin, comentario, estado, motivo_rechazo, desglose:{tramos:[{fecha,inicio,fin,horas,periodo,tipo_dia,factor_art33,recargo_dia,excede_tope,factor_total,monto|null}], total_horas, total_monto|null, advertencias:[…]}, registrada_en}`. Códigos en minúscula: `diurno|nocturno`, `laborable|descanso|feriado`. Una rechazada lleva `desglose: null`.
- **`monto` solo lo ven el supervisor en su bandeja, RRHH y la propia persona** (§6.6).
- Códigos: los de `calculo.rs`, más 400 `fecha_futura` (el fin no puede pasar de ahora), `fecha_muy_antigua`, `antes_del_ingreso`, `sin_departamento`, `sin_horario`, `motivo_obligatorio`; 409 `horas_extra_superpuestas` (con otra no rechazada de la misma persona; tocarse en el borde se permite), `transicion_invalida`, `registro_propio`.
- `horas_extra::reglas`: `enum EstadoHorasExtra`, `siguiente_estado(actual, accion) -> Result<…>`, `se_solapan(a, b) -> bool`, `dias_por_mes(dias_laborables: usize) -> Decimal` (6 → 26, 5 → 22), `valor_hora(salario: Decimal, dias_laborables: usize, jornada: TipoJornada) -> Decimal`, con `planilla::calculo::valor_hora`.
- `horas_extra::repo::horas_confirmadas_por_fecha(conexion, persona_id, desde, hasta) -> Result<HashMap<NaiveDate, Decimal>, ErrorApi>` desde `tramos_horas_extra`, de lunes de la semana del inicio a domingo de la del fin.
- Horario, feriados y jornada: los del departamento del registro en la fecha de inicio. El cálculo usa los recargos guardados en `configuracion`.
- **Confirmar** bloquea la fila del usuario `FOR UPDATE` y recalcula el desglose dentro de la transacción antes de guardar los tramos.

- [x] **Step 1: Pruebas unitarias:** `flujo_y_transiciones_invalidas` (tabla), `solape_y_borde`, `valor_hora_de_cinco_y_seis_dias` (880 con 5 días diurna → 5; 1040 con 6 → 5).
- [x] **Step 2: Pruebas de integración:** `flujo_completo_colaborador_supervisor_rrhh` (salario 880, lunes a viernes 08:00–17:00, 17:00–20:00 → 1 h × 1.25 + 2 h × 1.50; total 3 h y 21.25), `supervisor_va_directo_a_rrhh`, `departamento_sin_supervisor_va_a_rrhh`, `queda_sin_supervisor_despues_y_rrhh_lo_confirma`, `rechazo_con_motivo_en_ambos_niveles` (y sin motivo 400), `supervisor_de_otro_departamento_404`, `nadie_decide_lo_propio` (supervisor y quien pasa a RRHH), `rrhh_gerencia_y_admin_no_registran`, `dentro_del_horario_400`, `feriado_dentro_del_horario_pasa`, `futuro_400` y `muy_antiguo_400`, `superpuestas_409_y_borde_pasa`, `dos_superpuestas_a_la_vez_solo_entra_una`, `cruza_medianoche_parte_por_fecha`, `tope_semanal_cuenta_lo_confirmado`, `rechazadas_no_cuentan_en_el_tope`, `dos_confirmaciones_a_la_vez_cuentan_ambas` (concurrencia, Review Focus 2), `confirmada_no_cambia_con_los_recargos_ni_el_horario`, `sin_salario_monto_null`, `mudarse_conserva_el_departamento_del_registro`, `mias_solo_las_propias`, `confirmada_dos_veces_409`, `cada_paso_se_audita`.
- [x] **Step 3: Ver que fallan. Step 4: Implementar. Step 5: `cargo test` completo y clippy.**
- [x] **Step 6: Commit** — `feat(api): horas extra con doble aprobación y desglose por tramos`.

### Task 3: API — ausencias, tardanzas y horas extra en el calendario

**Files:** Modify `api/src/calendario/*.rs`, `api/tests/calendario.rs`.

**Interfaces:**
- `EventoDelCalendario.tipo` pasa a `TipoEvento { Vacaciones, PermisoDia, PermisoHoras, Ausencia, Tardanza, HorasExtra }` (códigos `ausencia`, `tardanza`, `horas_extra`; los demás no cambian). Campo nuevo `motivo: Option<String>` (solo ausencia y tardanza). Ni estado, ni comentario, ni montos.
- `calendario::reglas::ve_registro(tipo: TipoEvento, rol: Rol, es_mio: bool, es_su_supervisor: bool) -> bool`: ausencia siempre; tardanza y horas extra solo lo propio, el supervisor asignado, RRHH y Gerencia. `ve_motivo` = la regla existente `ve_tipo_de_permiso`.
- Ausencia: `fechas` = `dias_incidencia` en la ventana, sin horas. Tardanza: `hora_inicio` = `hora_llegada − minutos`, `hora_fin` = llegada. Horas extra: `fechas` = fechas de sus tramos en la ventana, horas del registro completo.
- Mismas reglas de alcance, inactivos, Admin y "lo propio siempre aparece".

- [x] **Step 1: Pruebas:** `quien_ve_cada_registro` (unitaria, tabla completa), `compañero_ve_ausencia_sin_motivo` (sin tilde ni ñ en el identificador: `companero_…`; el texto del motivo y la palabra `justificada` no están en el cuerpo), `companero_no_ve_tardanza_ni_horas_extra`, `supervisor_asignado_rrhh_y_dueno_ven_todo_con_motivo`, `otro_supervisor_del_departamento_no_ve_tardanzas`, `gerencia_ve_todo_sin_motivo`, `solo_lo_decidido_aparece`, `horas_extra_que_cruzan_medianoche_salen_en_dos_fechas`, `ausencia_que_cruza_la_ventana`. Las pruebas existentes pasan sin tocarlas.
- [x] **Step 2: Ver que fallan. Step 3: Implementar. Step 4: `cargo test` y clippy.**
- [x] **Step 5: Commit** — `feat(api): ausencias, tardanzas y horas extra en el calendario`.

### Task 4: Web — Ausencias y tardanzas

**Files:** Create `app/lib/incidencias/{incidencias_api,mis_incidencias,formulario_incidencia,tabla_incidencias,pantalla_incidencias}.dart`, `app/test/incidencias/…`; Modify `navegacion/{rutas,barra_superior}.dart`.

**Interfaces:** ruta `/incidencias` para `rolesQueSolicitan`. Menú: desplegable **Registros** (como *Organización*) con *Ausencias y tardanzas* y, desde la tarea 5, *Horas extra*. `class Incidencia`, `IncidenciasApi { mias(), delDepartamento(), pendientes(), registrar(...), decidir(id, decision) }`, `misIncidenciasProvider`.

**Pantalla:** formulario (*Ausencia | Tardanza*, fechas, hora de llegada, motivo con *Otro*, comentario), panel *Cómo funciona* con las reglas reales, e historial debajo; en pantallas angostas, en una columna. RRHH ve además *Registrar para* (él o un empleado, con búsqueda en `/api/empleados`) y *Decisión*. El supervisor ve debajo *De mi departamento*, solo lectura. El historial muestra estado, días o minutos, motivo y quién lo registró si fue otra persona.

- [x] **Step 1: Pruebas de widget:** `registra_ausencia_y_aparece_en_el_historial`, `tardanza_pide_hora_de_llegada`, `otro_exige_texto`, `rrhh_elige_persona_y_decision`, `colaborador_no_ve_esos_campos`, `supervisor_ve_su_departamento_sin_botones`, `muestra_el_error_de_la_api_sin_perder_lo_escrito`, `no_envia_dos_veces`, `error_al_cargar_con_reintentar`, `sin_desbordes_a_360_y_1280_px`, `gerencia_y_admin_no_entran`, `menu_registros_por_rol`.
- [x] **Step 2: Ver que fallan. Step 3: Implementar. Step 4: `flutter test` y `flutter analyze`.**
- [x] **Step 5: Commit** — `feat(app): pantalla de ausencias y tardanzas`.

### Task 5: Web — Horas extra

**Files:** Create `app/lib/horas_extra/{horas_extra_api,mis_horas_extra,formulario_horas_extra,dialogo_desglose,pantalla_horas_extra}.dart`, `app/test/horas_extra/…`; Modify `navegacion/`, `usuarios/roles.dart`.

**Interfaces:** `rolesQueRegistranHorasExtra = {'colaborador', 'supervisor'}`; ruta `/horas-extra`. Formulario: fecha, hora de inicio y de fin en bloques de 30 min y la casilla *Termina al día siguiente*. `class HorasExtra`, `class Tramo`, `HorasExtraApi { mias(), bandejaSupervisor(), bandejaRrhh(), registrar(...), aprobarSupervisor(id), confirmar(id), rechazar(id, motivo) }`, `DialogoDesglose({required HorasExtra registro})`: tabla con fecha, horario, período, tipo de día, horas, factor, monto, total y advertencias; "—" cuando no hay monto.

- [x] **Step 1: Pruebas:** `registra_y_aparece`, `termina_al_dia_siguiente_envia_la_fecha_correcta` (también de 31 dic a 1 ene), `solo_bloques_de_30`, `desglose_muestra_tramos_total_y_advertencia`, `sin_monto_muestra_guion`, `rechazada_muestra_el_motivo`, `error_de_la_api_visible`, `sin_desbordes_a_360_y_1280_px`, `rrhh_no_entra_a_registrar`.
- [x] **Step 2: Ver que fallan. Step 3: Implementar. Step 4: `flutter test` y `flutter analyze`.**
- [x] **Step 5: Commit** — `feat(app): pantalla de horas extra con desglose`.

### Task 6: Web — Aprobaciones con pestañas y calendario

**Files:** Create `app/lib/incidencias/bandeja_incidencias.dart`, `app/lib/horas_extra/bandeja_horas_extra.dart`; Modify `solicitudes/pantalla_aprobaciones.dart` (extraer el contenido actual a `solicitudes/bandeja_solicitudes.dart`), `calendario/{calendario_api,estilo_evento,leyenda,etiqueta_evento,dialogo_dia}.dart` y pruebas.

**Pantalla:** *Aprobaciones* con pestañas **Vacaciones y permisos**, **Horas extra** y, solo RRHH, **Ausencias y tardanzas**; cada una con su cantidad pendiente. Horas extra: persona, departamento, horario, total de horas, advertencia del tope visible en la fila, *Ver desglose*, *Aprobar* o *Confirmar*, *Rechazar* (motivo obligatorio, reutilizando `dialogo_rechazar`). Ausencias: *Justificada* / *Injustificada*, con confirmación. Calendario: eventos nuevos en la cuadrícula y el diálogo, con motivo si llega; la leyenda agrega *Ausencia* para todos, y *Tardanza* y *Horas extra*.

- [x] **Step 1: Pruebas:** `rrhh_ve_tres_pestanas_y_supervisor_dos`, `contador_por_pestana`, `confirmar_horas_extra_recarga_la_bandeja`, `rechazar_exige_motivo`, `advertencia_de_tope_visible`, `rrhh_justifica_ausencia`, `una_bandeja_que_falla_no_tumba_las_otras`, `calendario_pinta_ausencia_tardanza_y_horas_extra`, `mi_ausencia_dice_mi_ausencia`, `leyenda_con_los_tipos_nuevos`. Las pruebas existentes de aprobaciones pasan.
- [x] **Step 2: Ver que fallan. Step 3: Implementar. Step 4: `flutter test` y `flutter analyze`.**
- [x] **Step 5: Commit** — `feat(app): bandejas de horas extra y ausencias, y sus eventos en el calendario`.

### Task 7: QA de punta a punta, documentación y verificación final

**Files:** Create `QA/pruebas/09-ausencias-y-horas-extra.spec.ts`; Modify `QA/ayudas/*`, `QA/README.md`, `README.md`, diseño §6.1, §6.2 y §7 (decisiones de este plan).

- [x] **Step 1: Recorrido 09:** una colaboradora registra una ausencia y RRHH la justifica; RRHH registra una tardanza en su nombre (minutos correctos) como injustificada; intentar otra incidencia el mismo día muestra el error; la colaboradora registra horas extra que pasan las 18:00, la supervisora ve el desglose y aprueba, RRHH confirma; otro registro se rechaza y ella ve el motivo; el compañero ve *Ausencia* sin motivo y no ve tardanza ni horas extra; Gerencia no tiene *Registros*; la auditoría guarda a RRHH y a la colaboradora.
- [x] **Step 2: Suite completa:** `.\QA\correr.ps1` (01–09), `cargo test`, clippy, `cargo deny`, `flutter test` y `flutter analyze`.
- [x] **Step 3: Documentos, casillas de la issue #6, `MEMORY.md` y PR con `Closes #6`, sin fusionar.**
- [x] **Step 4: Commit** — `test(qa): recorrido 09 de ausencias y horas extra, y documentos al día`.

## Cambios durante la ejecución

La revisión final encontró casos que este plan no cubría; todos quedaron corregidos con su prueba:
- Una tardanza también impide aprobar vacaciones o permisos que se crucen; una ausencia no se registra sobre un permiso por horas aprobado (evita el doble descuento en los dos órdenes).
- Los minutos de tardanza descuentan también los permisos a mitad de turno; `incidencias.hora_inicio` guarda desde cuándo se cuenta.
- Horas extra: horario y tipo de día **por fecha**, y `confirmar` vuelve a validar (409).
- Antes del primer horario del departamento rige ese primero.
- `tramos_horas_extra.horas` es `DECIMAL(14,10)`: pendiente y confirmado dan el mismo monto.
- Para la rebanada 6: limitar una tardanza a lo que dura la jornada (hoy una llegada casi a la salida descontaría más que una ausencia) y tener presente que el monto de un registro confirmado se muestra con el salario y el horario actuales; lo congelado son horas y factores.
