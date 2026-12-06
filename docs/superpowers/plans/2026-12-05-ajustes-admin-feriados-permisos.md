# Ajustes: contraseña del Admin, feriados de varios días y recurrentes, permiso por horas de varios días — Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** que el Admin asigne contraseñas temporales a cualquier usuario, que RRHH cree feriados por rango y recurrentes, y que un permiso por horas cubra varios días con las mismas horas.

**Architecture:** Cambios sobre módulos existentes. Feriados: columna `recurrente` y expansión de los recurrentes en Rust dentro de las dos funciones de lectura de `feriados/repo.rs` (todo el resto de la API las usa). Permiso por horas: una fila de `cupos_solicitud` por (día laboral, franja) en vez de solo el primer día; los lectores que usan `fecha_inicio` pasan a leer los días de `cupos_solicitud`.

**Tech Stack:** Rust (Axum + SQLx, MariaDB 11.4), Flutter web (Riverpod, go_router), Playwright.

**Spec:** docs/superpowers/specs/2026-12-05-ajustes-admin-feriados-permisos-design.md (aprobado). Diseño general: docs/superpowers/specs/2026-11-26-gestio-libre-design.md.

## Global Constraints

- Identificadores, comentarios y textos en español; cada archivo nuevo empieza con un comentario que nombra su patrón (como los vecinos).
- Pruebas de Rust y Flutter **solo en Docker**: `docker compose run --rm rust cargo test`, clippy `docker compose run --rm rust sh -c "rustup component add clippy && cargo clippy --all-targets -- -D warnings"`, Flutter `docker compose run --rm flutter sh -c "flutter pub get && flutter test && flutter analyze"` (en un worktree sin `.env`, anteponer `MARIADB_ROOT_PASSWORD=x MARIADB_PASSWORD=x`).
- `dart format -l 120` en los archivos Dart tocados.
- Fechas en hora de Panamá (UTC−5 fija); fechas visibles `DD/MM/AAAA`.
- Las reglas viven en el servidor; la web solo ayuda.
- Cada commit termina con `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`. El implementer hace commit; no hace push.

## Contrato API (fijo para las líneas API y Web)

**Feriado (JSON):** `{"id", "fecha": "AAAA-MM-DD", "nombre", "activo", "precargado", "recurrente": bool}`.
- `GET /api/feriados?anio=A` → lista del año A. Un recurrente aparece en todo año ≥ al año de su fecha guardada, con `fecha` **proyectada** al año A (mismo `id`). Orden por fecha.
- `POST /api/feriados` (RRHH) body `{"fecha", "fecha_fin"?: "AAAA-MM-DD", "nombre", "recurrente"?: bool (false)}` → **201 con un arreglo** de los feriados creados (uno por día de `fecha` a `fecha_fin`; sin `fecha_fin`, un solo día). Todo o nada.
- `PUT /api/feriados/{id}` (RRHH) body `{"fecha", "nombre", "activo", "recurrente"}` → Feriado. Si queda recurrente, se guarda el **año original** con el día y mes de `fecha`; si no, se guarda `fecha` tal cual.
- Errores: 409 `feriado_duplicado` con mensaje `Ya hay un feriado el DD/MM/AAAA.` (la fecha del feriado existente que choca); 400 `rango_invalido` (`Hasta` antes de `Desde` o más de 31 días) con mensaje `El rango debe ir de Desde a Hasta y ser de 31 días como máximo.`; 400 `recurrente_29_febrero` con mensaje `Un feriado del 29 de febrero no puede repetirse cada año.`
- Choque: dos feriados (activos o no) chocan si alguna fecha en que ocurre uno es una fecha en que ocurre el otro (recurrente = mismo día y mes desde su año en adelante).

**Solicitud `permiso_horas`:** acepta `fecha_fin` ≥ `fecha_inicio`; mismo límite de rango que `permiso_dia`; `hora_inicio`/`hora_fin` iguales para cada día laboral del rango. Sin cambios de forma en el JSON de respuesta.

## Review Focus

1. Rango de consulta que cruza el año (20-12-2026 → 05-01-2027) devuelve el 25-12-2026 y el 01-01-2027 de feriados recurrentes.
2. Un recurrente creado con fecha de 2027 no aparece en 2026 (ni en cupos, calendario ni planilla de 2026).
3. Dos permisos por horas de varios días con la misma franja en días que no se cruzan no chocan; si comparten un día, sí.
4. Un permiso por horas sin goce del 13 al 17 de un mes se descuenta en dos quincenas: solo los días dentro de cada una.
5. Rango de feriados donde un solo día choca: no se crea ninguno y el mensaje nombra esa fecha.

---

### Task 1: Admin asigna contraseña temporal a cualquier usuario

**Files:**
- Modify: `api/src/usuarios/reglas.rs` (`puede_asignar_contrasena_temporal` y su prueba `quien_puede_asignar_contrasena_temporal`)
- Modify: `app/lib/usuarios/roles.dart` (`puedeAsignarContrasenaTemporal`) y su prueba en `app/test/usuarios/`
- Test: `api/tests/` (archivo de pruebas de usuarios existente)

**Interfaces:** sin cambios de firma.

- [x] **Step 1:** Cambiar la tabla de la prueba pura: Admin → {colaborador, supervisor, gerencia, rrhh} = true, Admin → admin = false; RRHH igual que hoy. Agregar prueba de integración `admin_asigna_temporal_a_supervisor_creado_por_rrhh` (200, y el supervisor debe cambiarla al entrar) y prueba web equivalente del botón *Contraseña temporal* en la fila de un supervisor para el Admin. Correr: fallan.
- [x] **Step 2:** `Rol::Admin => objetivo != Rol::Admin`; misma regla en Dart; actualizar el comentario `///` (spec 3 → este diseño). Correr cargo test, clippy y flutter en Docker: verde.
- [x] **Step 3:** Commit `feat: el Admin asigna contraseña temporal a cualquier usuario`.

### Task 2: Feriados API — rango y recurrentes

**Files:**
- Create: `api/migrations/0007_feriados_recurrentes.sql`
- Modify: `api/src/feriados/{modelo,repo,servicio,rutas}.rs`; Create `api/src/feriados/reglas.rs` (funciones puras)
- Test: `api/tests/feriados.rs`, `api/tests/organizacion_esquema.rs`

**Interfaces:**
- Produces (contrato de arriba). `feriados_activos_entre(desde, hasta) -> HashSet<NaiveDate>` y `feriados_con_nombre_entre(desde, hasta) -> Vec<(NaiveDate, String)>` conservan su firma y ahora incluyen las ocurrencias de los recurrentes.
- `reglas.rs`: `ocurrencias_entre(fecha_guardada: NaiveDate, recurrente: bool, desde: NaiveDate, hasta: NaiveDate) -> Vec<NaiveDate>` y `chocan(a: (NaiveDate, bool), b: (NaiveDate, bool)) -> bool`.

- [x] **Step 1: Pruebas que fallan.** Puras: `ocurrencias_entre` con rango que cruza el año (Review Focus 1), recurrente de 2027 no ocurre en 2026 (2), `chocan` en los 4 casos (único/único misma fecha; recurrente/único mismo día-mes en año ≥ y < al del recurrente; recurrente/recurrente mismo día-mes). Integración: `rrhh_crea_carnaval_de_tres_dias` (201, arreglo de 3, 3 eventos `feriado_creado`); `rango_con_un_dia_ocupado_no_crea_ninguno` (409 con `Ya hay un feriado el 16-02-2027.` y 0 filas nuevas); `rango_invalido` (Hasta < Desde y 32 días); `recurrente_29_febrero`; `recurrente_aparece_en_anios_siguientes_con_fecha_proyectada` (GET ?anio=2030); `recurrente_cuenta_como_feriado_para_cupos` (disponibilidad o calendario de un año posterior marca el día); `editar_recurrente_conserva_el_anio_original`; `precargados_son_recurrentes_y_sin_copia_2027` (reemplaza `migracion_precarga_feriados_de_2026_y_2027`). Ajustar las pruebas existentes al nuevo 201 en arreglo.
- [x] **Step 2:** Migración 0007: `ALTER TABLE feriados ADD COLUMN recurrente BOOL NOT NULL DEFAULT FALSE`; marcar recurrentes los precargados de 2026; borrar los precargados de 2027 cuyo día y mes coincide con uno de 2026.
- [x] **Step 3:** Implementar. Lectura: los únicos por `fecha BETWEEN` y los recurrentes con `YEAR(fecha) <= YEAR(hasta)` expandidos con `ocurrencias_entre`. Escritura en una transacción: validar rango y 29-feb, buscar choques contra todas las filas con `chocan` (bloqueando la tabla de feriados con `FOR UPDATE` sobre las filas leídas), insertar una fila por día, auditar cada una. Mantener la traducción de la clave única 1062 a `feriado_duplicado`.
- [x] **Step 4:** cargo test completo y clippy en Docker: verde. Commit `feat(api): feriados por rango y recurrentes`.

### Task 3: Permiso por horas de varios días — API

**Files:**
- Modify: `api/src/solicitudes/{servicio,reglas,repo,aprobaciones}.rs`, `api/src/planilla/recolector.rs`, `api/src/incidencias/repo.rs`
- Test: `api/tests/solicitudes.rs`, `api/tests/aprobaciones.rs`, `api/tests/planilla*.rs`, `api/tests/incidencias.rs`, pruebas puras de `solicitudes/reglas.rs`

**Interfaces:** contrato de arriba; sin cambios de JSON.

Puntos conocidos que asumen un día (verificar cada uno): `servicio.rs` `validar_fechas` (rechazo `fin != inicio`) y `preparar_datos` (laborable, horario y franjas solo de `fecha_inicio`; unidades de cupo solo de ese día → usar `dias_de_cupo` y emitir una unidad por día laboral × franja); `reglas.rs` `se_superpone` y `repo.rs` `activas_de_persona_entre` (comparan franjas sin fecha → deben comparar por día); `aprobaciones.rs` `verificar_sin_incidencias` (solo `fechas.0`); `planilla/recolector.rs` permiso sin goce y con goce por horas y su ajuste tardío (una vez en `fecha_inicio` → por cada día laboral dentro de la quincena, como `permiso_dia`); `incidencias/repo.rs` `dias_con_permiso_por_horas_aprobado` y `permisos_por_horas_aprobados` (usan `fecha_inicio` → leer los días de `cupos_solicitud`).

- [x] **Step 1: Pruebas que fallan.** `permiso_por_horas_de_varios_dias_ocupa_cada_dia_laboral` (lun–vie con un feriado en medio: 4 días × franjas); `permiso_por_horas_sin_dias_laborables_se_rechaza` (mismo error que `permiso_dia`); `permisos_por_horas_misma_franja_en_dias_distintos_no_chocan` y `..._que_comparten_un_dia_chocan` (Review Focus 3); `franja_llena_en_el_tercer_dia_devuelve_el_permiso_de_varios_dias` (aprobaciones); `permiso_sin_goce_horas_entre_dos_quincenas` (Review Focus 4: 13–17, 2 h/día → 3 días en la 1.ª quincena, 2 en la 2.ª); `ausencia_el_segundo_dia_de_un_permiso_por_horas_da_409` y tardanza equivalente. Correr: fallan.
- [x] **Step 2:** Implementar los puntos listados. Correr cargo test completo y clippy en Docker: verde (las pruebas viejas de un día siguen pasando).
- [x] **Step 3:** Commit `feat(api): permiso por horas de varios días`.

### Task 4: Feriados Web — rango y "Se repite cada año"

**Files:**
- Modify: `app/lib/feriados/{feriados_api,formulario_feriado,pantalla_feriados}.dart`
- Test: `app/test/feriados/pantalla_feriados_test.dart`

**Interfaces:** Consumes el contrato. `FeriadosApi.crear(DateTime desde, String nombre, {DateTime? hasta, bool recurrente = false}) -> Future<List<Feriado>>`; `editar(int id, {required DateTime fecha, required String nombre, required bool activo, required bool recurrente})`; `Feriado.recurrente`.

- [x] **Step 1: Pruebas que fallan** (MockClient): `crear_rango_envia_fecha_fin_y_recurrente`; `hasta_vacio_crea_un_dia`; `recurrente_muestra_cada_anio_en_la_lista`; `editar_muestra_y_envia_se_repite_cada_anio`; `fecha_repetida_muestra_el_mensaje` sigue pasando con el nuevo texto.
- [x] **Step 2:** Formulario nuevo: *Nombre*, *Desde*, *Hasta (opcional)*, casilla *Se repite cada año*. Al editar: *Fecha* (como hoy), *Activo* y *Se repite cada año* (sin *Hasta*). En la lista, la etiqueta *Cada año* junto al nombre de los recurrentes. Flutter en Docker + analyze: verde.
- [x] **Step 3:** Commit `feat(app): feriados por rango y recurrentes`.

### Task 5: Permiso por horas de varios días — Web

**Files:**
- Modify: `app/lib/solicitudes/formulario_solicitud.dart`, `app/lib/solicitudes/solicitudes_api.dart` (`textoDeFechas`)
- Test: `app/test/solicitudes/formulario_solicitud_test.dart`, prueba de `textoDeFechas`

**Interfaces:** sin cambios de API.

Puntos conocidos: `formulario_solicitud.dart` borra y oculta *Fecha de fin* en por horas, envía `fecha_fin = inicio`, y revisa franjas llenas y el primer día lleno solo en el día de inicio.

- [x] **Step 1: Pruebas que fallan:** `permiso_por_horas_muestra_fecha_de_fin_y_la_envia`; `fecha_de_fin_vacia_envia_el_mismo_dia`; `avisa_si_la_franja_esta_llena_en_cualquier_dia_del_rango` (con la disponibilidad cargada); `textoDeFechas` de por horas de varios días → `07-12-2026 al 11-12-2026, 14:00–16:00` y de un día igual que hoy.
- [x] **Step 2:** Implementar; la ayuda de franjas llenas revisa cada día laboral del rango que esté en la disponibilidad cargada (el servidor manda). Flutter en Docker + analyze: verde.
- [x] **Step 3:** Commit `feat(app): permiso por horas de varios días`.

### Task 6: QA de punta a punta y README

**Files:**
- Create: `QA/pruebas/13-ajustes.spec.ts`; Modify: `QA/pruebas/04-organizacion-rrhh.spec.ts` si cambia el formulario de feriados, `QA/ayudas/pantallas.ts`, `QA/README.md`, `README.md`

- [x] **Step 1:** Spec 13 con tres recorridos: (a) el Admin pone contraseña temporal a un supervisor creado por RRHH y este debe cambiarla al entrar; (b) RRHH crea Carnaval con *Desde/Hasta* (3 filas) y un feriado *Se repite cada año* que aparece al cambiar al año siguiente con *Cada año*; (c) un colaborador pide un permiso por horas de varios días, el texto muestra el rango y las horas, y RRHH lo aprueba.
- [x] **Step 2:** README: en Rebanada 1 (feriados por rango y recurrentes), Rebanada 2 (permiso por horas de varios días) y en usuarios (el Admin asigna contraseña temporal a cualquiera). `.\QA\correr.ps1` completo: verde.
- [x] **Step 3:** Commit `test(qa): recorrido 13 de ajustes` (+ README).
