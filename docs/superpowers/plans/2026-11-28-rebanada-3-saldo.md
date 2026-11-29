# Rebanada 3 — Saldo de vacaciones: Plan de implementación

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Cada persona ve en *Mi portal* su saldo de vacaciones calculado desde la fecha de ingreso; supervisor y RRHH ven la advertencia cuando una solicitud lo dejaría negativo; RRHH completa los datos laborales y ajusta saldos con motivo y auditoría.

**Architecture:** El saldo **no se guarda**: se calcula siempre con `días_desde_ingreso / 11 − vacaciones aprobadas + ajustes`, así cancelar una solicitud devuelve los días sin escribir nada. Módulo nuevo `api/src/saldo/` (rutas → servicio → repo, reglas puras aparte). El repo de saldo tiene una **consulta de solo lectura** (modelo de lectura) que une usuarios, solicitudes y ajustes en un solo SQL; así `solicitudes` depende de `saldo` y no al revés (sin ciclos). En Flutter: `app/lib/saldo/`, `app/lib/mi_portal/` y `app/lib/empleados/`.

**Tech Stack:** el mismo de las rebanadas 0–2. **No se agrega ninguna dependencia.**

**Spec:** [diseño](../specs/2026-11-26-gestio-libre-design.md) §5, §6.2, §6.4 (último punto), §6.5, §6.8, §7, §9. Issue: #4.

## Global Constraints

- Siguen vigentes las Global Constraints de las rebanadas [0](2026-11-26-rebanada-0-base.md), [1](2026-11-27-rebanada-1-organizacion.md) y [2](2026-11-28-rebanada-2-solicitudes.md): español, identificadores sin tildes, patrón nombrado en la cabecera de cada archivo, comentario de una línea en cada función pública, SQL solo con `.bind()`, errores `{"error","mensaje"}`, Rust compilado y probado dentro de Docker, "hoy" con `fechas::hoy_en_panama()`.
- **No se modifican** las migraciones 0001–0003; lo nuevo va en `api/migrations/0004_saldo.sql`.
- Decimales en JSON como **texto** (serde de `rust_decimal`), redondeados a 2 decimales y normalizados (`"8.64"`, `"8"`).
- **Nada bloquea por saldo**: las vacaciones adelantadas se permiten; solo se advierte.
- Texto exacto de la advertencia: `Saldo actual: 8. Solicita: 15. Quedaría en −7.` (signo menos tipográfico `−`, U+2212). Los enteros se redondean **hacia abajo** (8.64 → 8; −6.36 → −7), para que saldo − solicitud cuadre siempre.
- Orden de bloqueo: **usuarios (por id ascendente) → departamento → solicitudes**.
- Rama `rebanada-3-saldo`; un commit por tarea y `git push` después de cada commit.

## Review Focus

1. **Saldo negativo con decimales:** 8.64 días y pide 15 → *Quedaría en −7* (nunca −6). → Tarea 1.
2. **Cancelar unas vacaciones aprobadas devuelve los días**, y rechazarlas o devolverlas los saca de *en trámite*. → Tarea 2.
3. **Dos personas de RRHH se ajustan el saldo entre sí a la vez**: los dos ajustes quedan guardados, sin deadlock. → Tarea 2.
4. **Un fin de semana o feriado dentro de unas vacaciones descuenta saldo** (días calendario), pero un permiso de día no descuenta nada. → Tareas 1 y 2.
5. **Persona sin fecha de ingreso** (dato opcional) o con fecha de ingreso futura: acumula 0, la app lo dice y nada falla. → Tareas 1, 2 y 4.

## Decisiones de este plan (para que Gabriel las revise)

- **Tomados** = días calendario de las vacaciones **aprobadas** (también las futuras: el descuento ocurre al aprobar, §6.5). **En trámite** = días calendario de las `pendiente_supervisor` y `pendiente_rrhh`; no se restan de *disponibles*.
- **Ajustes:** de −365 a 365 días, distintos de 0, con máximo 2 decimales; motivo obligatorio de 1 a 300 caracteres. Son **solo de agregar**: un error se corrige con otro ajuste (queda el historial). Los triggers de la tabla rechazan `UPDATE` y `DELETE`, igual que en la auditoría.
- **RRHH puede ajustar su propio saldo** (auditado), igual que se autoaprueba sus solicitudes (§6.2): si hay una sola persona de RRHH, nadie más podría cargarle su saldo inicial. En cambio, **no puede cambiar su propio salario ni su fecha de ingreso** (403 `datos_propios`): eso lo hace el Admin.
- **Empleados** = personas **activas** con rol colaborador, supervisor o RRHH (las que piden días). Otro id → 404.
- **Advertencia en las bandejas:** la API manda los números (`aviso_saldo`) en toda solicitud de vacaciones pendiente; la pantalla la resalta solo si quedaría negativa.
- La fecha de ingreso que escribe RRHH no puede ser futura ni anterior a 1950 (400 `fecha_ingreso_invalida`).

---

## Estructura de archivos

```
api/migrations/0004_saldo.sql            ajustes_saldo + triggers de solo agregar
api/src/saldo/{mod,reglas,modelo,repo,servicio,rutas}.rs
api/src/solicitudes/{aprobaciones,modelo}.rs   (modificar) aviso_saldo en las dos bandejas
api/src/{lib,app}.rs                     (modificar)
api/tests/saldo.rs, api/tests/aprobaciones.rs (agregar casos)
app/lib/saldo/{saldo_api,mi_saldo}.dart
app/lib/mi_portal/{mi_portal,tarjetas_saldo}.dart
app/lib/inicio/pantalla_inicio.dart      (modificar) muestra Mi portal a quien solicita
app/lib/empleados/{empleados_api,lista_empleados,pantalla_empleados,dialogo_ajuste_saldo,dialogo_datos_laborales}.dart
app/lib/solicitudes/{solicitudes_api,formulario_solicitud,dialogo_aprobar,pantalla_aprobaciones}.dart (modificar)
app/lib/navegacion/{rutas,barra_superior}.dart (modificar)
app/test/{saldo,mi_portal,empleados}/…
QA/pruebas/06-saldo-de-vacaciones.spec.ts, QA/ayudas/{pantallas,entorno}.ts
```

---

### ✓ Task 1: Esquema y reglas puras del saldo

**Files:** Create `api/migrations/0004_saldo.sql`, `api/src/saldo/{mod,reglas}.rs`; Modify `api/src/lib.rs`.

**Interfaces (produce):**
- Tabla `ajustes_saldo(id BIGINT UNSIGNED PK AUTO_INCREMENT, usuario_id FK→usuarios NOT NULL, dias DECIMAL(6,2) NOT NULL, motivo VARCHAR(300) NOT NULL, registrado_por FK→usuarios NOT NULL, creado_en DATETIME(3) NOT NULL, INDEX(usuario_id, creado_en))` + triggers `ajustes_saldo_sin_update` y `ajustes_saldo_sin_delete` (mensaje *"Los ajustes de saldo no se pueden modificar"*).
- `saldo::reglas`:
  - `const DIAS_POR_DIA_ACUMULADO: i64 = 11`.
  - `dias_calendario(inicio, fin) -> i64` (ambos inclusive).
  - `acumulados(fecha_ingreso: Option<NaiveDate>, hoy) -> Decimal` (sin redondear; `None` o futura → 0; el mismo día de ingreso → 0; 11 días después → 1).
  - `#[derive(Clone, Debug, PartialEq)] struct Saldo { acumulados, tomados, en_tramite, ajustes, disponibles: Decimal }` y `calcular_saldo(fecha_ingreso, hoy, tomados: Decimal, en_tramite: Decimal, ajustes: Decimal) -> Saldo`.
  - `a_dias_enteros(dias: Decimal) -> i64` (`floor`).
  - `redondear(dias: Decimal) -> Decimal` (2 decimales, normalizado).
  - `#[derive(Serialize)] struct AvisoSaldo { saldo_actual: i64, dias_solicitados: i64, saldo_resultante: i64, negativo: bool }` y `aviso_de_saldo(disponibles: Decimal, dias_solicitados: i64) -> AvisoSaldo` (`negativo` ⇔ `saldo_resultante < 0`).
  - `validar_dias_de_ajuste(dias: Decimal) -> Result<Decimal, ErrorApi>` (400 `dias_invalidos`, *"Los días deben ser distintos de 0, entre −365 y 365, con máximo 2 decimales."*).
  - `validar_fecha_ingreso(fecha, hoy) -> Result<NaiveDate, ErrorApi>` (400 `fecha_ingreso_invalida`).

- [x] **Step 1: Pruebas unitarias** en `reglas.rs`: `acumula_un_dia_cada_once` (0, 10→0.909…, 11→1, 330→30), `sin_fecha_o_futura_no_acumula`, `dias_calendario_incluye_fin_de_semana_y_ambos_extremos` (2027-03-01..07 = 7; un día = 1), `formula_completa` (ingreso hace 330 días, tomados 10, ajustes 2.5 → 22.5; en trámite 5 no resta), `aviso_redondea_hacia_abajo` (8.64 y 15 → 8, 15, −7, negativo; 15 y 15 → 0, no negativo; −0.5 y 1 → −1, 1, −2), `ajuste_valido_e_invalido` (0, 365.01, −365.01, 1.005 fallan; −3, 12.5, 365 pasan), `fecha_de_ingreso_valida_e_invalida`.
- [x] **Step 2: Correr y ver que fallan** — `docker compose run --rm rust cargo test saldo`.
- [x] **Step 3: Implementar.**
- [x] **Step 4: Correr** — verde.
- [x] **Step 5: Commit** — `feat(api): esquema de ajustes y reglas puras del saldo de vacaciones`.

### ✓ Task 2: API de mi saldo, empleados y ajustes

**Files:** Create `api/src/saldo/{modelo,repo,servicio,rutas}.rs`, `api/tests/saldo.rs`; Modify `api/src/app.rs`.

**Interfaces (produce):**
- `GET /api/saldo/mio` (colaborador, supervisor, rrhh; otros 403) → `DetalleSaldo { fecha_ingreso, saldo: SaldoPublico, ajustes: [AjustePublico] }`; `SaldoPublico { acumulados, tomados, en_tramite, ajustes, disponibles: texto decimal, disponibles_enteros: i64 }`; `AjustePublico { id, dias, motivo, registrado_por: "Nombre Apellido", creado_en }`, el más reciente primero.
- `GET /api/empleados?pagina=&por_pagina=&buscar=` (RRHH) → `{ empleados: [{ id, nombre_completo, cedula, rol, departamento: {id,nombre}|null, fecha_ingreso, salario_mensual, saldo: SaldoPublico }], pagina, por_pagina, total, total_paginas }`. `buscar` (opcional, `trim`, máximo 80) filtra por nombre, apellido o cédula con `LIKE` y `%`/`_`/`\` escapados. **Una sola consulta** para los saldos de la página (sin N+1). Misma validación de paginación que usuarios.
- `GET /api/empleados/{id}` (RRHH) → `DetalleSaldo` más los datos del empleado (para el historial del diálogo).
- `POST /api/empleados/{id}/ajustes` (RRHH) `{ dias, motivo }` → 201 `DetalleSaldo`. En una transacción: bloquea al empleado (`FOR UPDATE`) y al actor (`LOCK IN SHARE MODE`) **en orden de id**, verifica que sea empleado, inserta, audita `saldo_ajustado` (entidad `usuario`, entidad_id = empleado, `en_nombre_de` `None`, anterior `{disponibles}`, nuevo `{disponibles, dias, motivo}`).
- `PUT /api/empleados/{id}/datos-laborales` (RRHH) `{ fecha_ingreso?, salario_mensual? }` → el empleado. Reutiliza `usuarios::servicio::editar` (audita `usuario_editado`) tras validar que sea empleado, que no sea uno mismo (403 `Prohibido` no sirve: usar 409 `datos_propios`, *"Tus propios datos laborales los cambia el Administrador."*) y `validar_fecha_ingreso`.
- `saldo::repo::saldos_de(conexion, ids: &[u64]) -> HashMap<u64, DatosDeSaldo>` (fecha_ingreso, tomados, en_tramite, ajustes) con subconsultas agregadas por persona; `saldo::servicio::saldo_de(conexion, usuario_id) -> Saldo` para reutilizar en la Tarea 3.

- [x] **Step 1: Pruebas de integración** en `api/tests/saldo.rs` (ayudantes de `comun/solicitudes.rs`; la fecha de ingreso se fija con SQL relativa a `hoy_en_panama()` para que las cifras no caduquen):
  - `mi_saldo_desde_la_fecha_de_ingreso` (ingreso hace 330 días → acumulados `"30"`, disponibles `"30"`).
  - `vacaciones_pendientes_son_en_tramite_y_aprobadas_tomadas` (2027-03-01..07 → en_tramite 7 → aprobada: tomados 7, disponibles 23; permiso de día aprobado no cambia nada).
  - `cancelar_una_aprobada_devuelve_los_dias`; `rechazada_sale_de_tramite`.
  - `sin_fecha_de_ingreso_acumula_cero`.
  - `rrhh_ajusta_con_motivo_y_queda_auditado` (12.5, historial con nombre de quien registró, evento con anterior y nuevo).
  - `ajuste_sin_motivo_o_con_dias_invalidos_se_rechaza` (motivo `"   "`, 301 caracteres, 0, 366, 1.005).
  - `solo_rrhh_ve_y_ajusta` (colaborador, supervisor, gerencia, admin → 403 en los 4 endpoints de empleados; sin sesión → 401; sin `X-Gestio` → 403 csrf).
  - `gerencia_y_admin_no_tienen_saldo` (403 en `/api/saldo/mio`; 404 al ajustar a una gerencia, a un admin, a un inactivo y a un id inexistente).
  - `nadie_ve_el_saldo_de_otro` (mi saldo siempre es el de la sesión).
  - `los_ajustes_no_se_pueden_modificar_ni_borrar` (UPDATE y DELETE directos fallan).
  - `empleados_paginados_y_con_busqueda` (incluye `%` literal que no encuentra a todos; gerencia, admin e inactivos no aparecen; saldos correctos de cada uno).
  - `rrhh_completa_datos_laborales_pero_no_los_suyos` (futura → 400; suyos → 409 `datos_propios`; audita `usuario_editado`).
  - `dos_de_rrhh_se_ajustan_a_la_vez` (`tokio::join!`, 20 rondas; ambos 201 y suma correcta).
- [x] **Step 2: Correr y ver que fallan.**
- [x] **Step 3: Implementar.**
- [x] **Step 4: Correr** — `cargo test` completo y clippy sin avisos.
- [x] **Step 5: Commit** — `feat(api): mi saldo, empleados y ajustes manuales con auditoría`.

### ✓ Task 3: Advertencia de saldo en las bandejas

**Files:** Modify `api/src/solicitudes/{aprobaciones,modelo,rutas}.rs`, `api/tests/aprobaciones.rs`.

**Interfaces (produce):** las dos bandejas agregan `aviso_saldo: AvisoSaldo | null` (solo vacaciones). La del supervisor pasa a `Vec<SolicitudParaSupervisor>` (`#[serde(flatten)] solicitud` + `aviso_saldo`). Los saldos se piden **una vez** con `saldo::repo::saldos_de` para todas las personas de la bandeja.

- [x] **Step 1: Pruebas** en `aprobaciones.rs`: `supervisor_ve_aviso_de_saldo_negativo` (ingreso hace 95 días = 8.63 y pide 15 días → `{8, 15, -7, true}`), `rrhh_ve_aviso_de_saldo` (suficiente → `negativo: false`), `permiso_no_trae_aviso_de_saldo`, `aprobar_con_saldo_negativo_se_permite` (200 y disponibles negativos en `/api/saldo/mio`), `rrhh_se_autoaprueba_con_saldo_negativo`.
- [x] **Step 2: Correr y ver que fallan.** — [x] **Step 3: Implementar.** — [x] **Step 4: `cargo test` completo y clippy.**
- [x] **Step 5: Commit** — `feat(api): advertencia de saldo en las bandejas`.

### ✓ Task 4: Web — Mi portal y advertencia de saldo

**Files:** Create `app/lib/saldo/{saldo_api,mi_saldo}.dart`, `app/lib/mi_portal/{mi_portal,tarjetas_saldo}.dart`, `app/test/mi_portal/mi_portal_test.dart`, `app/test/saldo/saldo_api_test.dart`; Modify `inicio/pantalla_inicio.dart`, `solicitudes/{solicitudes_api,formulario_solicitud,dialogo_aprobar,pantalla_aprobaciones}.dart` y sus pruebas.

**Interfaces (produce):**
- `AvisoSaldo { saldoActual, diasSolicitados, saldoResultante, negativo, texto }`, con `AvisoSaldo.fromJson` y `AvisoSaldo.calcular(saldoActual, diasSolicitados)`; `texto` es **el único lugar** de la app con la frase de la advertencia. `SaldoApi.mio()`, `saldoApiProvider`, `miSaldoProvider` (`AsyncNotifier.autoDispose`, `recargar()`), `diasCalendario(inicio, fin)` sin errores por cambio de hora (usar `DateTime.utc`).
- **Inicio:** conserva *Hola, Nombre* y el rol. Para `rolesQueSolicitan` agrega *Mi portal*: 4 tarjetas (*Disponibles*, *Acumulados*, *Tomados*, *En trámite*), nota con los ajustes si los hay (*"Incluye ajustes de RRHH: +12.5 días."*) o si falta la fecha de ingreso (*"Recursos Humanos aún no registra tu fecha de ingreso: todavía no acumulas días."*), acciones rápidas (*Nueva solicitud*, que abre el formulario ahí mismo y al enviar recarga; *Mis solicitudes*; *Aprobaciones* si `rolesQueAprueban`), *Últimas solicitudes* (5) y *Ajustes de saldo* (si hay). Gerencia y Admin ven el saludo de siempre. Errores de carga con *Reintentar*. *Disponibles* negativo en color de error.
- **Formulario:** al abrir pide también el saldo; en vacaciones con fechas muestra *"Días solicitados: N."* y, si quedaría negativo, la advertencia resaltada (no bloquea el envío). Si el saldo no carga, el formulario funciona igual sin la advertencia.
- **Bandejas:** columna *Saldo* (texto solo en vacaciones; color de error si es negativo) y recuadro en *Aprobar* si `negativo`.

- [x] **Step 1: Pruebas de widgets:** `texto_de_la_advertencia` (exacto, con `−`), `mi_portal_muestra_los_cuatro_numeros`, `mi_portal_avisa_sin_fecha_de_ingreso`, `gerencia_y_admin_no_piden_saldo`, `formulario_advierte_saldo_negativo_y_deja_enviar`, `formulario_funciona_si_el_saldo_falla`, `permiso_no_muestra_saldo`, `bandeja_muestra_saldo_y_dialogo_advierte`, `error_de_saldo_permite_reintentar`.
- [x] **Step 2: Ver que fallan.** — [x] **Step 3: Implementar.** — [x] **Step 4: `flutter test` y `flutter analyze` sin avisos.**
- [x] **Step 5: Commit** — `feat(app): Mi portal y advertencia de saldo`.

### ✓ Task 5: Web — Empleados (RRHH)

**Files:** Create `app/lib/empleados/*.dart`, `app/test/empleados/pantalla_empleados_test.dart`; Modify `navegacion/{rutas,barra_superior}.dart` y sus pruebas.

**Interfaces (produce):** ruta `/empleados` (`rolesConAccesoAOrganizacion`), entrada *Empleados* dentro del desplegable *Organización*. Tabla paginada *Nombre, Cédula, Departamento, Ingreso, Salario, Disponibles, Tomados, En trámite, Acciones* con campo *Buscar*; *Datos laborales* (oculto en la propia fila) y *Ajustar saldo* (campos *Días (+ suma, − resta)* y *Motivo*, vista del resultado *"Quedará en N días."*, historial de ajustes). Acepta coma o punto decimal. Ante 400/409 muestra el mensaje de la API en el diálogo.

- [x] **Step 1: Pruebas:** `lista_empleados_con_saldo`, `ajustar_envia_dias_y_motivo_y_recarga`, `ajustar_sin_motivo_no_envia`, `coma_decimal_se_envia_como_punto`, `error_de_la_api_se_ve_en_el_dialogo`, `datos_laborales_envia_solo_lo_cambiado`, `rrhh_no_ve_datos_laborales_en_su_fila`, `buscar_pide_la_primera_pagina`, `colaborador_no_entra_a_empleados`.
- [x] **Step 2–4:** ver que fallan, implementar, `flutter test` y `flutter analyze`.
- [x] **Step 5: Commit** — `feat(app): empleados, datos laborales y ajustes de saldo`.

### ✓ Task 6: QA de punta a punta, documentación y verificación final

**Files:** Create `QA/pruebas/06-saldo-de-vacaciones.spec.ts`; Modify `QA/ayudas/{pantallas,entorno}.ts`, `README.md`, este plan.

- [x] **Step 1: Recorrido** (en serie, personas propias con cédulas y correos nuevos, departamento *Bodega*): el Admin crea RRHH, supervisora y colaborador sin fecha de ingreso; el colaborador ve el aviso de fecha de ingreso; RRHH registra la fecha de ingreso (hoy − 110 días → 10 acumulados) desde *Empleados*; el colaborador pide vacaciones de 15 días y ve *"Saldo actual: 10. Solicita: 15. Quedaría en −5."*; la supervisora y RRHH ven la advertencia y aprueban; el portal muestra −5 disponibles y 15 tomados; RRHH ajusta +12.5 con motivo → 7.5 y el historial se ve en el portal; el colaborador cancela → 22.5. La auditoría contiene `saldo_ajustado` y `usuario_editado`.
- [x] **Step 2: `.\QA\correr.ps1`** — pruebas 01–06 en verde.
- [x] **Step 3: Verificación final** — `cargo test`, clippy, `cargo deny check`, `flutter test`, `flutter analyze`.
- [x] **Step 4: README** (qué se puede hacer en la rebanada 3), ✓ en este plan y en la issue #4.
- [x] **Step 5: Commit** — `test(qa): recorrido del saldo de vacaciones de punta a punta`; push y PR con "Closes #4".
