# Rebanada 7 — Panel de Gerencia y consulta de auditoría: Plan de implementación

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Gerencia y RRHH ven un panel de solo lectura (quién falta hoy, ranking de ausencias/tardanzas/permisos, horas extra pagadas, saldos extremos y solicitudes atrasadas), y RRHH y Admin consultan la auditoría con filtros por persona, fecha y tipo.

**Architecture:** Dos módulos de solo lectura en la API con las capas de siempre (`rutas → servicio → repo`, reglas puras aparte): `api/src/gerencia/` (reutiliza `calendario::servicio::calendario` para "fuera hoy" y `saldo` para los saldos) y `api/src/auditoria/` (el archivo actual pasa a `auditoria/mod.rs` sin cambios; se le suman `catalogo` puro, `repo`, `servicio` y `rutas`). En Flutter, `app/lib/gerencia/` y `app/lib/auditoria/` con el patrón `*_api.dart → notifier Riverpod autoDispose → pantalla`, y un desplegable nuevo **Reportes** en el menú. Sin migraciones.

**Tech Stack:** el de las rebanadas 0–6. Sin dependencias nuevas.

**Spec:** [diseño §6.8 y §8](../specs/2026-11-26-gestio-libre-design.md) + **[contrato fijo](2026-12-05-contrato-api-gerencia.md)** (rutas, JSON, reglas de cálculo y textos de la interfaz; manda sobre este plan en todo detalle). Issue #8. Stitch: "Seguridad y Logs Globales – Escritorio" (solo la tabla de eventos) para Auditoría y "Centro de Reportes – Escritorio" (tarjetas arriba, filtros, tabla) como estilo del panel, que no tiene maqueta propia.

## Global Constraints

- Siguen vigentes las de las rebanadas 0–6 ([plan 6](2026-12-04-rebanada-6-planilla.md)): español, identificadores sin tildes, patrón nombrado en la cabecera de cada archivo, comentario de una línea en cada función pública, SQL solo con `.bind()`, errores `{"error","mensaje"}`, Rust compilado y probado dentro de Docker (`docker compose run --rm rust cargo test`), "hoy" con `fechas::hoy_en_panama()`.
- **Solo lectura:** ninguna ruta de esta rebanada escribe en la base (tampoco en `auditoria`). No hay pantalla ni ruta para editar o borrar auditoría.
- **Privacidad:** el panel nunca incluye tipo de permiso, motivo, comentario ni goce de sueldo (Gerencia ve *Permiso* y *Ausencia*). Los `valor_anterior`/`valor_nuevo` se muestran como dato, nunca se interpretan como HTML.
- **RRHH no ve al Admin** en la auditoría (ni en `total`, ni en `/api/auditoria/personas`); el Admin lo ve todo.
- Todo número decimal sale como texto con 2 decimales (`rust_decimal`, nunca `f64`); en Dart se muestra tal como llega.
- Esquinas rectas; widgets de `package:material_ui/material_ui.dart`; `dart format -l 120`; nada exclusivo del navegador.
- **Líneas en paralelo** (decisión de Gabriel, rebanada 6): API (T1→T2) en el árbol principal, rama `rebanada-7-gerencia`; Web (T3→T4) en `../calendario_empresarial-web`, rama `rebanada-7-web`; QA (T5) en `../calendario_empresarial-qa7`, rama `rebanada-7-qa`. Cada línea toca solo su carpeta (`api/`, `app/`, `QA/`); el plan, el contrato, el README y la issue los toca solo el orquestador. Un commit por tarea; **Sonnet programa y prueba; Opus revisa el diff antes del push**.

## Review Focus

1. **Ausencia de varios días que cruza de un mes a otro:** en el ranking cuenta solo los días dentro del mes elegido. → Tarea 1 (`ranking_solo_decididos_y_del_periodo`).
2. **RRHH busca actividad del Admin** (filtro por su id, tipo Sesión, o cuenta el total): no aparece nada del Admin ni se delata en `total`. → Tarea 2 (`rrhh_no_ve_eventos_del_admin`).
3. **Evento a las 23:30 de Panamá** (04:30 UTC del día siguiente): entra con `hasta` = ese día y no con `desde` = el día siguiente. → Tarea 2 (`rango_de_fechas_en_hora_de_panama`).
4. **Solicitud enviada hace exactamente 48 horas:** no cuenta como "más de 2 días"; a las 48 h y 1 s, sí. → Tarea 1 (prueba pura `mas_de_dos_dias_en_el_borde` y `pendientes_y_mas_de_48_horas`).
5. **Gerencia mira el panel con un permiso de "Cita médica" hoy:** ve *Permisos: Ana*, nunca el tipo ni el motivo, ni en la pantalla ni en el JSON. → Tarea 1 (`panel_no_muestra_motivos`) y Tarea 5.

---

## Estructura de archivos

```
api/src/gerencia/{mod,reglas,modelo,repo,servicio,rutas}.rs        (nuevos)
api/src/auditoria.rs → api/src/auditoria/mod.rs                     (git mv, sin cambios de contenido salvo `pub mod`)
api/src/auditoria/{catalogo,modelo,repo,servicio,rutas}.rs          (nuevos)
api/src/{lib,app}.rs                                                (modificar: registrar gerencia y rutas de auditoría)
api/tests/{gerencia,consulta_auditoria}.rs
app/lib/gerencia/{gerencia_api,panel_gerencia,pantalla_panel_gerencia,secciones_panel}.dart
app/lib/auditoria/{auditoria_api,consulta_auditoria,pantalla_auditoria,dialogo_detalle_evento}.dart
app/lib/usuarios/roles.dart, app/lib/navegacion/{rutas,barra_superior}.dart   (modificar)
app/test/gerencia/…, app/test/auditoria/…
QA/pruebas/{11-panel-gerencia,12-auditoria}.spec.ts, QA/ayudas/{entorno,pantallas}.ts
```

---

### Task 1: API — Panel de Gerencia

**Files:** Create `api/src/gerencia/{mod,reglas,modelo,repo,servicio,rutas}.rs`, `api/tests/gerencia.rs`; Modify `api/src/{lib,app}.rs`.

**Interfaces:**
- Consumes: `calendario::servicio::calendario(estado, actor, ConsultaCalendario { desde, hasta, departamento_id })` (eventos con `tipo` vacaciones/permiso_dia/permiso_horas/ausencia/tardanza/horas_extra; Gerencia y RRHH ven toda la empresa); `saldo::repo::saldos_de(conexion, &[u64]) -> HashMap<u64, DatosDeSaldo>` + `saldo::servicio::saldo_calculado(&DatosDeSaldo) -> Saldo`; `solicitudes::modelo::{PersonaResumen, DepartamentoResumen}`; `auth::middleware::exigir_rol`.
- Produces: `GET /api/gerencia/panel` exactamente como §1 del contrato. Reglas puras en `gerencia::reglas`:
  - `rango_del_mes(anio: i32, mes: u32) -> (NaiveDate, NaiveDate)`; `validar_periodo(anio: Option<i32>, mes: Option<u32>, hoy: NaiveDate) -> Result<(i32, u32), ErrorApi>` (400 `periodo_invalido`).
  - `horas_de_franjas(franjas: u32) -> Decimal` (× 0.5); `mas_de_dos_dias(enviada_en: NaiveDateTime, ahora_utc: NaiveDateTime) -> bool` (> 48 h); `dias_esperando(enviada_en, ahora_utc) -> i64` (días completos).
  - `ordenar_ranking(filas: &mut [FilaRanking])` con el orden del contrato.

- [x] **Step 1: Pruebas puras** en `gerencia/reglas.rs`: `rango_de_febrero_y_bisiesto` (2026-02 → 01..28; 2028-02 → 01..29), `periodo_por_defecto_y_errores` (ninguno → mes de `hoy`; solo `anio` → 400; mes 0 y 13 → 400; año 1999 → 400), `horas_de_franjas` (3 → `1.50`), `mas_de_dos_dias_en_el_borde` (justo 48 h → false; 48 h + 1 s → true), `dias_esperando_cuenta_dias_completos` (71 h → 2), `orden_del_ranking` (más ausencias primero; empate → tardanzas, minutos, permisos y nombre).
- [x] **Step 2: Pruebas de integración** en `api/tests/gerencia.rs` (registros decididos insertados directo, como `tests/comun/planilla.rs`; "hoy" = `hoy_en_panama()`; período de prueba 2026-10):
  - `solo_gerencia_y_rrhh` (colaborador, supervisor, admin → 403; sin sesión → 401).
  - `fuera_hoy_por_departamento` (vacaciones aprobadas que incluyen hoy, permiso de día aprobado hoy y ausencia validada hoy salen en su departamento; ausencia `registrada`, tardanza de hoy y solicitud pendiente no salen; departamento sin nadie fuera no sale).
  - `panel_no_muestra_motivos` (permiso de tipo "Cita médica" hoy y ausencia con motivo: el cuerpo de la respuesta, como texto, no contiene `tipo_permiso`, `motivo` ni "Cita médica").
  - `ranking_cuenta_dias_y_minutos` (2 días injustificados + 1 justificado; tardanzas de 30 y 45 min → `tardanzas` 2, `minutos_tardanza` 75; permiso de día de 1 día → `"1.00"`; permiso por horas de 3 franjas → `"1.50"`; orden correcto entre dos personas).
  - `ranking_solo_decididos_y_del_periodo` (registrada, rechazada y pendiente no cuentan; una ausencia del 2026-10-30 al 2026-11-02 cuenta 2 días en octubre; persona sin nada no aparece).
  - `horas_extra_de_quincenas_cerradas` (insertar directo en `planillas`/`recibos`/`lineas_recibo`/`origenes_linea`: una quincena cerrada de octubre con líneas `horas_extra` de dos departamentos y un `ajuste` con orígenes `tramo_horas_extra` → suman; un borrador y una cerrada de noviembre no suman; `null` → "Sin departamento").
  - `saldos_mayor_a_30_y_negativos` (ajuste +40 → `mas_de_30`; ajuste −5 → `negativos`; justo 30 no sale; inactivo y gerencia no salen).
  - `pendientes_y_mas_de_48_horas` (`enviada_en` hace 49 h → cuenta y sale en `antiguas` con `dias_esperando` 2; hace 47 h → solo en `total`; aprobada → no cuenta).
  - `filtro_por_departamento` (cada sección se limita al departamento pedido según la regla del contrato).
  - `periodo_invalido_y_departamento_inexistente` (mes 13 → 400 `periodo_invalido`; `departamento_id` 999999 → 404 `departamento_no_existe`).
  - `panel_vacio` (sin registros → listas vacías, `total` 0, 200).
- [x] **Step 3: Ver que fallan. Step 4: Implementar.** Una consulta agregada por sección (sin N+1); el filtro de departamento va en el SQL.
- [x] **Step 5:** `cargo test` completo y clippy sin avisos.
- [x] **Step 6: Commit** — `feat(api): panel de Gerencia de solo lectura`.

### Task 2: API — consulta de auditoría

**Files:** `git mv api/src/auditoria.rs api/src/auditoria/mod.rs`; Create `api/src/auditoria/{catalogo,modelo,repo,servicio,rutas}.rs`, `api/tests/consulta_auditoria.rs`; Modify `api/src/app.rs`.

**Interfaces:**
- Consumes: el mismo `exigir_rol`; la validación de paginación de usuarios (`usuarios::servicio`, errores `pagina_invalida`/`por_pagina_invalido`): reutilizarla si es pública o volverla pública, no copiarla.
- Produces: `GET /api/auditoria` y `GET /api/auditoria/personas` exactamente como §2 del contrato. `auditoria::catalogo` (puro): `enum Categoria { Sesion, Usuarios, Organizacion, Solicitudes, Incidencias, HorasExtra, Saldo, Planilla, Otros }` con `codigo()` y `desde_codigo(&str) -> Result<Categoria, ErrorApi>` (400 `tipo_invalido`; `otros` no se acepta), `categoria_de(accion: &str) -> Categoria`, `texto_de(accion: &str) -> String`, `acciones_de(c: Categoria) -> &'static [&'static str]` (para `accion IN (...)` en el SQL). Las firmas de escritura de `auditoria` (`registrar`, `registrar_cambios`, `registrar_creacion`, `diferencias`) **no cambian**.

- [x] **Step 1: Pruebas puras** en `catalogo.rs`: `cada_accion_conocida_tiene_categoria_y_texto` (las 45 acciones de la tabla del contrato, con su categoría y texto exactos), `accion_desconocida_va_a_otros`, `tipo_desde_codigo` (`solicitudes` ok; `otros` y `xyz` → 400 `tipo_invalido`), `acciones_de_es_inversa_de_categoria_de`.
- [x] **Step 2: Pruebas de integración** en `api/tests/consulta_auditoria.rs` (eventos insertados directo con `creado_en` fijo; la tabla solo admite INSERT):
  - `solo_rrhh_y_admin` (colaborador, supervisor, gerencia → 403; sin sesión → 401).
  - `reciente_primero_y_paginado` (25 eventos, `por_pagina=10&pagina=3` → 5 eventos, `total` 25, `total_paginas` 3).
  - `filtra_por_persona` (hecho por, a nombre de y sobre su usuario salen; un evento de otra persona no).
  - `filtra_por_tipo` (`tipo=planilla` incluye `parametros_planilla_cambiados` y `bono_creado`; `tipo=xyz` → 400 `tipo_invalido`).
  - `rango_de_fechas_en_hora_de_panama` (evento a `2026-12-06 04:30:00` UTC entra con `hasta=2026-12-05` y no con `desde=2026-12-06`; uno a `2026-12-06 05:00:00` UTC es del 6; `desde` > `hasta` → 400 `rango_invalido`).
  - `paginacion_invalida` (`pagina=0` → 400 `pagina_invalida`; `por_pagina=101` → 400 `por_pagina_invalido`).
  - `rrhh_no_ve_eventos_del_admin` (eventos con actor admin, a nombre de admin y sobre el usuario admin: RRHH no los ve y `total` no los cuenta; `persona_id`=admin → lista vacía; el Admin sí los ve).
  - `evento_con_formato_del_contrato` (`fecha_hora` termina en `Z`; `actor` con `rol`; `actor` null cuando `usuario_id` es NULL; `accion_texto` y `categoria` correctos; `valor_anterior`/`valor_nuevo` tal cual).
  - `personas_para_el_filtro` (RRHH sin admins, Admin con todos; incluye inactivos; orden apellido, nombre).
  - `consultar_no_agrega_eventos` (el conteo de `auditoria` no cambia tras consultar).
- [x] **Step 3: Ver que fallan. Step 4: Implementar.** Convertir `desde`/`hasta` a UTC (`desde` 00:00 Panamá = 05:00 UTC; `hasta` exclusivo = día siguiente 05:00 UTC). El filtro "no Admin" va en el SQL (subconsulta sobre `usuarios.rol = 'admin'`), no después de paginar.
- [x] **Step 5:** `cargo test` completo y clippy sin avisos.
- [x] **Step 6: Commit** — `feat(api): consulta de auditoría con filtros para RRHH y Admin`.

### Task 3: Web — Panel de Gerencia y menú Reportes

**Files:** Create `app/lib/gerencia/{gerencia_api,panel_gerencia,pantalla_panel_gerencia,secciones_panel}.dart`, `app/test/gerencia/*_test.dart`; Modify `app/lib/usuarios/roles.dart`, `app/lib/navegacion/{rutas,barra_superior}.dart`.

**Interfaces:**
- Consumes: §1 y §3 del contrato; `cliente_api.dart` (`get`, `ErrorApi`); `tema/error_con_reintento`, `tema/tabla_desplazable`; patrón de grupo desplegable de `barra_superior.dart` (como *Planilla*).
- Produces: `roles.dart`: `rolesConPanelGerencia = {'gerencia', 'rrhh'}`, `rolesConAuditoria = {'rrhh', 'admin'}`. Grupo **Reportes** en `barra_superior.dart` con *Panel de Gerencia* (`/gerencia`) — T4 le agrega *Auditoría* (`/auditoria`). Ruta `/gerencia` en `rolesPorRuta`. `GerenciaApi.panel({int? anio, int? mes, int? departamentoId}) -> Future<PanelGerencia>`.

- [x] **Step 1: Pruebas** (`MockClient`): `muestra tarjetas y las cinco secciones con los textos del contrato`; `cambiar Departamento, Año o Mes vuelve a pedir con esos parámetros`; `textos de secciones vacías`; `Gerencia ve Reportes con solo Panel de Gerencia; RRHH ve Panel; colaborador y supervisor no ven Reportes`; `/gerencia redirige si el rol no tiene acceso`; `error con reintento`.
- [x] **Step 2: Ver que fallan. Step 3: Implementar** con el estilo del "Centro de Reportes" de Stitch (fila de 4 tarjetas, fila de filtros, secciones en tarjetas; tablas con `tabla_desplazable`). En pantallas angostas, las tarjetas pasan a 2 × 2.
- [x] **Step 4:** `flutter test` y `flutter analyze` limpios.
- [x] **Step 5: Commit** — `feat(app): panel de Gerencia y menú Reportes`.

### Task 4: Web — Auditoría

**Files:** Create `app/lib/auditoria/{auditoria_api,consulta_auditoria,pantalla_auditoria,dialogo_detalle_evento}.dart`, `app/test/auditoria/*_test.dart`; Modify `app/lib/navegacion/{rutas,barra_superior}.dart`.

**Interfaces:**
- Consumes: §2 y §3 del contrato; `rolesConAuditoria` y el grupo Reportes de T3; el campo de fecha del formulario de ausencias (`app/lib/incidencias/`); `feriados_api.dart` (`fechaParaApi`, `fechaParaPersonas`).
- Produces: ruta `/auditoria`; entrada *Auditoría* en Reportes; `AuditoriaApi.eventos({int pagina, int? personaId, DateTime? desde, DateTime? hasta, String? tipo}) -> Future<PaginaAuditoria>`, `AuditoriaApi.personas() -> Future<List<PersonaAuditoria>>`.

- [x] **Step 1: Pruebas** (`MockClient`): `tabla con columnas del contrato y hora de Panamá` (`2026-12-05T14:22:10.123Z` → `05/12/2026 09:22`); `actor null se muestra Sistema`; `Ver abre el diálogo con Antes y Después por clave` (clave solo en uno de los dos → el otro vacío); `sin valores no hay botón Ver`; `cambiar un filtro pide con sus parámetros y vuelve a la página 1`; `Limpiar filtros`; `Anterior/Siguiente y Página X de Y`; `vacío`; `Admin ve Reportes con solo Auditoría; RRHH ve ambas`.
- [x] **Step 2: Ver que fallan. Step 3: Implementar** (tabla de "Seguridad y Logs" de Stitch, sin tarjetas de métricas). Los valores JSON se muestran como texto plano (objetos anidados con `jsonEncode`).
- [x] **Step 4:** `flutter test` y `flutter analyze` limpios.
- [x] **Step 5: Commit** — `feat(app): consulta de auditoría con filtros`.

### Task 5: QA — recorridos 11 y 12

**Files:** Create `QA/pruebas/{11-panel-gerencia,12-auditoria}.spec.ts`; Modify `QA/ayudas/{entorno,pantallas}.ts` (personas `personasGerencia` nuevas, Page Objects del panel y de la auditoría).

- [x] **Step 1: 11-panel-gerencia** — el Admin crea un departamento, una gerencia, una RRHH y dos colaboradores; se siembran (API o `ayudas/registros-pasados.ts`) vacaciones aprobadas que incluyen hoy, un permiso de día aprobado hoy de un tipo con nombre propio, una ausencia validada hoy y registros del mes pasado. Gerencia abre **Reportes → Panel de Gerencia**: ve a cada persona en *Vacaciones*/*Permisos*/*Ausencias*, **no** ve el nombre del tipo de permiso, ve el ranking del mes pasado al elegir ese mes, y el filtro *Departamento* limita las secciones. RRHH también entra. Un colaborador no ve *Reportes* y `/gerencia` no le abre; `GET /api/gerencia/panel` con su sesión → 403.
- [x] **Step 2: 12-auditoria** — RRHH abre **Reportes → Auditoría**, filtra por *Persona* (un colaborador con una solicitud) y por *Tipo* = *Solicitudes*, abre **Ver** y ve *Antes*/*Después*; con *Tipo* = *Sesión* no aparece ningún evento del Admin. El Admin entra a Auditoría y sí ve su inicio de sesión. Gerencia no ve *Auditoría*; `GET /api/auditoria` con su sesión → 403. No hay botones de editar ni borrar en la tabla.
- [x] **Step 3:** cuando T1–T4 estén unidas a la rama, correr `.\QA\correr.ps1` completo (01–12) y que pase.
- [x] **Step 4: Commit** — `test(qa): recorridos del panel de Gerencia y de la auditoría`.

### Task 6: Cierre (orquestador)

- [x] Unir `rebanada-7-web` y `rebanada-7-qa` a `rebanada-7-gerencia`; `cargo test`, clippy, `flutter test`, `flutter analyze` y QA 01–12 en verde.
- [x] Revisión final de la rama (Opus) y su ronda de arreglos.
- [x] Diseño §8 y §6.8: de *Propuesta* a *Decidido* con las decisiones de Gabriel; README (pantallas y roles); `MEMORY.md`; casillas de este plan y de la issue #8.
- [x] PR `rebanada-7-gerencia` → `main` con **"Closes #8"**, sin fusionar.
