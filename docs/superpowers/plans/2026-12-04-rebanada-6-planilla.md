# Rebanada 6 — Planilla quincenal, décimo tercer mes y recibos: Plan de implementación

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** RRHH genera, recalcula y cierra la planilla de cada quincena y de cada partida del XIII mes, con bonos, trazabilidad por línea, ajustes de quincenas anteriores y CSV; cada persona ve y descarga sus recibos en PDF.

**Architecture:** El cálculo sigue puro en `api/src/planilla/` (se corrige y se agrega el XIII). Encima, las capas de siempre: un **recolector** lee los registros de cada persona y arma los datos del cálculo; el **servicio** guarda borradores y cierres (`rutas → servicio → repo`). En Flutter: `app/lib/planilla/` (RRHH), `app/lib/recibos/` (todos) y `app/lib/descargas/` (guardar archivos detrás de una interfaz).

**Tech Stack:** el de las rebanadas 0–5. Dependencias nuevas **solo en Flutter**: `pdf`, `printing` y `web` (versión exacta, fijada como las demás). Migración nueva: `0006_planilla.sql`.

**Spec:** [anexo de la rebanada 6](../specs/2026-12-04-planilla-design.md) (manda) + [diseño §6.6](../specs/2026-11-26-gestio-libre-design.md). Issue #7. Stitch: "Pre-nómina Quincenal y Módulo de Pagos – Web" y "Recibo Digital de Pago" (sin ACH, QR, MITRADEL, aportes patronales ni XIII provisionado), y las pantallas de XIII que se crean en la Tarea 5.

## Global Constraints

- Siguen vigentes las de las rebanadas 0–5 ([plan 5](2026-11-29-rebanada-5-ausencias-horas-extra.md)): español, identificadores sin tildes, patrón nombrado en la cabecera de cada archivo, comentario de una línea en cada función pública, SQL solo con `.bind()`, errores `{"error","mensaje"}`, Rust compilado y probado dentro de Docker, "hoy" con `fechas::hoy_en_panama()`.
- **Dinero:** `rust_decimal`, nunca `f64`; redondeo a 2 decimales por línea, mitad lejos de cero (`planilla::redondear_monto`). En JSON los decimales van como texto. En Dart, los montos se muestran tal como llegan (texto); no se suman en `double`.
- `dias_por_mes` = 22 (5 días) o 26 (6 días); `dias_por_quincena` = 11 o 13: usar `horas_extra::reglas::dias_por_mes`, no duplicarla.
- **Una planilla cerrada no cambia:** toda escritura sobre ella responde 409 `planilla_cerrada`. Los recibos de una cerrada se leen de lo guardado, nunca se recalculan.
- **Orden de bloqueo:** planilla (`FOR UPDATE`) → usuarios (id ascendente). **Nada de `DELETE` que pueda no encontrar filas** (gap lock → deadlock): al recalcular, borrar recibos, líneas y orígenes del borrador **por los id leídos antes**.
- Solo RRHH usa planilla, bonos, parámetros y CSV (403 al resto). Un recibo ajeno por `/api/recibos` responde 404.
- Se audita en la misma transacción: generar, recalcular, bono (crear, editar, quitar), cerrar y parámetros (antes/después).
- Textos de bonos: 1–100 caracteres con `validacion::validar_texto`; se muestran como dato.
- Esquinas rectas; nada exclusivo del navegador fuera de `app/lib/descargas/` (implementación web detrás de una importación condicional). Widgets: `package:material_ui/material_ui.dart`. `dart format -l 120`.
- Rama `rebanada-6-planilla`; un commit por tarea y `git push` después de cada commit. **Sonnet programa y prueba; Opus revisa el diff y la evidencia antes de cada commit.**

## Review Focus

1. **Un registro aprobado después de cerrar su quincena:** se paga o descuenta una sola vez, en la siguiente, como ajuste; unas vacaciones o un permiso con goce tardíos no cambian el dinero. → Tarea 3 (`tardio_*`).
2. **Dos cierres simultáneos de la misma planilla, o un bono que se agrega mientras se cierra:** queda un solo cierre y el bono entra completo o se rechaza con 409. → Tarea 3 (`dos_cierres_a_la_vez_solo_uno`, `bono_tras_cerrar_409`).
3. **Persona que entra a mitad de quincena o al último día:** se le paga solo lo trabajado, con el ISR prorrateado, y el neto no queda negativo por la retención. → Tareas 1 y 2.
4. **Cambio de salario, horario o parámetros después del cierre:** el recibo cerrado y su PDF muestran lo mismo que al cerrar. → Tareas 3 y 7.
5. **Concepto de bono o nombre con `=`, `+`, `-`, `@` o comas:** el CSV no ejecuta fórmulas ni corre columnas. → Tarea 6.

---

## Estructura de archivos

```
api/migrations/0006_planilla.sql
api/src/planilla/{calculo,configuracion,quincena}.rs        (modificar)
api/src/planilla/{dias,decimo}.rs                          (nuevos, puros)
api/src/planilla/{modelo,recolector,repo,servicio,cierre,decimo_servicio,presentacion,rutas}.rs
api/src/recibos/{mod,servicio,rutas}.rs                    (Mis recibos)
api/src/catalogos/{rutas,servicio}.rs                      (modificar) parámetros de planilla
api/src/incidencias/reglas.rs                              (modificar) tardanza máx. 6 h
api/src/{lib,app}.rs                                       (modificar)
api/tests/{planilla,planilla_cierre,decimo,recibos}.rs, api/tests/comun/planilla.rs
app/lib/descargas/{guardar_archivo,guardar_archivo_web,guardar_archivo_otro}.dart
app/lib/planilla/{planilla_api,planilla_actual,pantalla_planilla,tabla_planilla,detalle_recibo_rrhh,dialogo_bono,csv_planilla,pestana_decimo}.dart
app/lib/recibos/{recibos_api,pantalla_mis_recibos,vista_recibo,pdf_recibo}.dart
app/lib/catalogos/formulario_parametros_planilla.dart, app/lib/mi_portal/duracion_solicitud.dart (modificar)
app/lib/{navegacion,usuarios}/…                            (modificar)
QA/pruebas/10-planilla.spec.ts, QA/ayudas/*
```

---

### Task 1: Cálculo puro corregido, XIII mes y tardanza de 6 horas

**Files:** Modify `api/src/planilla/{calculo,configuracion,quincena,mod}.rs`, `api/src/incidencias/reglas.rs`; Create `api/src/planilla/{dias,decimo}.rs`.

**Interfaces (produce):**
- `ConfiguracionPlanilla`: campos nuevos con `#[serde(default)]`: `porcentaje_css_decimo` (7.25), `porcentaje_seguro_educativo_decimo` (0), `porcentaje_isr_decimo` (0), `empresa_nombre` ("Gestio Libre S.A."), `empresa_ruc` (""). `fn con_dias_laborables(&self, dias_por_semana: usize) -> Self` (fija `dias_por_mes` con `horas_extra::reglas::dias_por_mes` y `dias_por_quincena = dias_por_mes / 2`). `validar(&self) -> Result<(), ErrorApi>` (porcentajes 0–100, tabla ISR ordenada y sin huecos).
- `planilla::dias`: `dias_laborables_entre(desde, hasta, horarios: &[HorarioVigencia]) -> u32` (días de la semana laborables según el horario vigente en cada fecha; **los feriados cuentan**); `dias_pagables(q: Quincena, ingreso: Option<NaiveDate>, horarios, dias_por_quincena: Decimal) -> Decimal` (ingreso ≤ inicio o `None` → `dias_por_quincena`; ingreso > fin → 0; si no, `min(dias_laborables_entre(ingreso, fin), dias_por_quincena)`).
- `DatosQuincenaEmpleado`: **sale** `rangos_vacaciones`; **entran** `dias_pagables: Decimal`, `dias_vacaciones: Decimal` (laborables ya contados), `bonos: Vec<BonoCalculo { concepto: String, monto: Decimal }>`.
- `calcular_recibo` (misma firma): salario ordinario = `r2(salario × dias_pagables / dias_por_mes) − vacaciones`, con `dias_vacaciones` topado en `dias_pagables`; si `dias_pagables = dias_por_quincena`, el total es exactamente `r2(salario/2)`. Línea `"Bonos"` (ingreso) con el total y `detalle` = los bonos. Bonos gravables para CSS y SE. ISR = `r2(retencion_isr_quincenal × dias_pagables / dias_por_quincena)`. `LineaRecibo` gana `clase: ClaseLinea` (`SalarioOrdinario, Vacaciones, HorasExtra, Bonos, Ajuste, Ausencia, Tardanza, PermisoHoras, PermisoDia, Css, SeguroEducativo, Isr, Decimo`) y `detalle: Option<serde_json::Value>`.
- `planilla::decimo` (puro): `Partida { anio: i32, numero: u8 }` (1 = paga 15-abr y cubre 16-dic del año anterior → 15-abr; 2 = 16-abr → 15-ago; 3 = 16-ago → 15-dic), `Partida::nueva(anio, numero) -> Result<Self, ErrorApi>`, `inicio()`, `fin()`, `quincenas() -> Vec<Quincena>` (8, en orden), `etiqueta()` ("XIII mes – 3.ª partida 2026"). `DevengadoQuincena { quincena: Quincena, monto: Decimal, estimado: bool }`. `calcular_decimo(partida, &[DevengadoQuincena], cfg) -> ReciboCalculado` (línea `Decimo` con `cantidad` = total devengado y `detalle` = las 8 quincenas; CSS, SE e ISR con los porcentajes `_decimo` sobre el monto).
- `incidencias::reglas::MINUTOS_MAXIMOS_TARDANZA = 360`; `calcular_tardanza` rechaza más de 360 con 400 `tardanza_excede_6_horas` y mensaje exacto **"Más de 6 horas de retraso se registra como ausencia."**

- [x] **Step 1: Pruebas unitarias** (casos a mano; horario lunes a viernes; quincena 2027-03-01..15 = 11 laborables):
  - `quincena_completa_suma_medio_salario` (880 → ordinario 440.00, sin línea de vacaciones), `vacaciones_en_dias_laborables` (880, 3 días → vacaciones 120.00, ordinario 320.00), `vacaciones_topadas_en_los_dias_pagables`, `seis_dias_por_semana` (1040, 13 días → valor_día 40, quincena 520.00).
  - `ingreso_a_mitad_de_quincena` (ingreso 2027-03-08 → `dias_pagables` 6; ordinario 240.00), `ingreso_despues_del_fin_da_cero`, `ingreso_el_ultimo_dia` (2027-03-15 → 1 día, 40.00), `feriado_entre_semana_cuenta_como_pagable`.
  - `tardanza_y_permisos_con_valor_hora` (880 diurna, 90 min → 7.50; 2 h sin goce → 10.00; 1 día sin goce → 40.00), `ausencia_injustificada` (2 días → 80.00).
  - `deducciones_de_ley` (base 440 → CSS 42.90, SE 5.50; ISR de 880 → 2.54), `isr_prorrateado` (6 de 11 días → 1.38), `bonos_gravables_sin_tocar_isr` (bono 50: base 490 → CSS 47.78, SE 6.13, ISR 2.54; línea "Bonos" con detalle), `ajuste_positivo_y_negativo`.
  - `partida_periodos_y_quincenas` (1.ª de 2027 = 2026-12-16..2027-04-15, 8 quincenas; 3.ª de 2026 = 2026-08-16..2026-12-15), `partida_invalida` (0 y 4), `decimo_de_ocho_quincenas` (8 × 440 → 3520 / 12 = 293.33; CSS 7.25 % = 21.27; SE 0; ISR 0; neto 272.06), `decimo_marca_estimadas`.
  - `configuracion_vieja_sin_campos_nuevos_se_lee` (JSON sin los campos `_decimo` → defaults), `configuracion_invalida`.
  - `tardanza_de_6_horas_pasa_y_de_361_minutos_no` (en `incidencias/reglas.rs`).
- [x] **Step 2: Ver que fallan. Step 3: Implementar** (ajustar las pruebas viejas de `calculo.rs` que suponían 30/15 a los casos de arriba). **Step 4:** `cargo test` completo y clippy sin avisos.
- [x] **Step 5: Commit** — `feat(api): cálculo de planilla con 22/26 días, bonos, XIII mes y tardanza máxima de 6 h`.

### Task 2: API — generar, recalcular y consultar la quincena

**Files:** Create `api/migrations/0006_planilla.sql`, `api/src/planilla/{modelo,recolector,repo,servicio,presentacion,rutas}.rs`, `api/tests/planilla.rs`, `api/tests/comun/planilla.rs`; Modify `api/src/planilla/mod.rs`, `api/src/{lib,app}.rs`.

**Migración 0006** (todas las tablas de la rebanada):
- `planillas`: `tipo ENUM('quincena','decimo')`, `anio`, `mes NULL`, `mitad ENUM('primera','segunda') NULL`, `partida TINYINT NULL`, `inicio DATE`, `fin DATE`, `estado ENUM('borrador','cerrada')`, `configuracion JSON NULL` (copia al cerrar), `generada_por`, `generada_en`, `recalculada_en`, `cerrada_por NULL`, `cerrada_en NULL`; `UNIQUE (tipo, inicio)`.
- `recibos`: `planilla_id`, `persona_id`, copia de `nombre_completo`, `cedula`, `departamento` (texto), `fecha_ingreso NULL`, `salario_mensual NULL`, `tipo_jornada NULL`, `dias_pagables`, `total_ingresos`, `total_descuentos`, `base_gravable`, `css`, `seguro_educativo`, `isr`, `neto`, `saldo_vacaciones DECIMAL NULL` (al cerrar), `advertencias JSON`; `UNIQUE (planilla_id, persona_id)`.
- `lineas_recibo`: `recibo_id`, `orden`, `clase`, `tipo ENUM('ingreso','descuento','deduccion')`, `concepto VARCHAR(200)`, `cantidad DECIMAL(14,4) NULL`, `monto DECIMAL(12,2)`, `quincena_origen VARCHAR(20) NULL`, `detalle JSON NULL`.
- `origenes_linea`: `linea_id`, `tipo_registro ENUM('solicitud','incidencia','tramo_horas_extra')`, `registro_id`, `fecha DATE`, `con_efecto BOOL`; índice `(tipo_registro, registro_id, fecha)`.
- `bonos`: `planilla_id`, `persona_id`, `concepto VARCHAR(100)`, `monto DECIMAL(12,2)`, `creado_por`, `creado_en`, `actualizado_en`.

**Interfaces (produce):**
- `modelo::PersonaPlanilla { id: u64, nombre_completo, cedula, departamento_id: Option<u64>, departamento_nombre: Option<String>, fecha_ingreso: Option<NaiveDate>, salario_mensual: Option<Decimal> }`.
- `recolector::datos_de_persona(conexion, persona: &PersonaPlanilla, q: Quincena, cfg: &ConfiguracionPlanilla) -> Result<DatosConOrigenes, ErrorApi>`: `DatosConOrigenes { datos: DatosQuincenaEmpleado, origenes: HashMap<ClaseLinea, Vec<Origen>>, advertencias: Vec<String> }`, `Origen { tipo_registro, registro_id, fecha, con_efecto }`. Lee **solo** lo aprobado/confirmado/validado (anexo §5.3), con el horario de cada fecha (`con_primer_horario_desde_siempre` + `horario_en`) y los feriados activos. Horas extra: por tramo congelado, `horas × factor_total × valor_hora(fecha)`.
- `POST /api/planillas/quincenas` (rrhh) `{anio, mes, mitad:"primera"|"segunda"}` → 201 `PlanillaDetalle`. 400 `quincena_futura` (inicio > hoy); 409 `ya_hay_borrador`, `no_es_la_siguiente` (debe ser la siguiente a la última cerrada; la primera es libre), `ya_existe`.
- `POST /api/planillas/{id}/recalcular` (rrhh) → 200 `PlanillaDetalle`; conserva los bonos.
- `GET /api/planillas?tipo=quincena|decimo` (rrhh) → `[{id, tipo, etiqueta, inicio, fin, estado}]`, recientes primero.
- `GET /api/planillas/{id}` (rrhh) → `PlanillaDetalle { id, tipo, etiqueta, inicio, fin, estado, totales: {ingresos, descuentos, deducciones, neto}, avisos: {sin_salario: [PersonaResumen], sin_departamento: [...], neto_negativo: [...], quincenas_sin_cerrar: [etiqueta]}, recibos: [ReciboResumen {persona: {id, nombre_completo, cedula}, departamento, salario_mensual, dias_pagables, conceptos: {<clase>: monto}, total_ingresos, total_descuentos, deducciones, neto, advertencias}] }`.
- `GET /api/planillas/{id}/recibos/{persona_id}` (rrhh) → `Recibo { planilla: {id, tipo, etiqueta, inicio, fin, estado}, empresa: {nombre, ruc}, persona: {nombre_completo, cedula, departamento, fecha_ingreso}, salario_mensual, tipo_jornada, dias_pagables, lineas: [{clase, tipo, concepto, cantidad, monto, quincena_origen, detalle, origenes: {cantidad_registros, registros: [{tipo_registro, registro_id, fecha, con_efecto}]}}], bonos: [{id, concepto, monto}], totales..., neto, saldo_vacaciones }`.
- Quién entra: activos con rol colaborador, supervisor o rrhh. Sin salario o sin departamento: recibo con montos en 0 y advertencia (no se calcula). Sin fecha de ingreso: quincena completa y advertencia.
- `planilla::dias` usa `solicitudes::reglas::HorarioVigencia`.
- `tests/comun/planilla.rs`: insertan directo en tablas registros ya decididos con fechas pasadas fijas (`vacaciones_aprobadas`, `permiso_sin_goce`, `ausencia_injustificada`, `tardanza_injustificada`, `horas_extra_confirmadas` con tramos) y `generar_quincena(app, rrhh, anio, mes, mitad)`. Quincenas de prueba: **2026-10 primera y segunda** (pasadas, lunes a viernes).

- [x] **Step 1: Pruebas de integración** (`api/tests/planilla.rs`): `genera_borrador_con_quien_debe_entrar` (gerencia, admin e inactivos fuera), `ordinario_vacaciones_y_descuentos_desde_los_registros` (montos a mano), `solo_entran_registros_decididos` (pendientes, rechazadas, justificadas y con goce no descuentan), `horas_extra_por_tramo_y_fecha` (un registro que cruza al día 16 cuenta solo su tramo del 15), `vacacion_que_cruza_dos_quincenas_se_parte`, `ingreso_a_mitad_paga_desde_el_ingreso`, `sin_salario_sin_departamento_y_sin_ingreso_avisan`, `recalcular_toma_el_salario_nuevo`, `quincena_futura_400`, `segundo_borrador_409`, `no_es_la_siguiente_409`, `trazabilidad_por_linea` (la línea de horas extra lista sus tramos), `solo_rrhh` (colaborador, supervisor, gerencia y admin → 403; sin sesión → 401), `generar_y_recalcular_se_auditan`.
- [x] **Step 2: Ver que fallan. Step 3: Implementar. Step 4:** `cargo test` completo y clippy.
- [x] **Step 5: Commit** — `feat(api): borrador de la quincena con trazabilidad por línea`.

### Task 3: API — bonos, cierre, registros tardíos y parámetros

**Files:** Create `api/src/planilla/cierre.rs`, `api/tests/planilla_cierre.rs`; Modify `api/src/planilla/{recolector,servicio,repo,rutas}.rs`, `api/src/catalogos/{rutas,servicio}.rs`.

**Interfaces (produce):**
- `POST /api/planillas/{id}/bonos` `{persona_id, concepto, monto}` → 201 y recalcula el borrador; `PUT /api/planillas/{id}/bonos/{bono_id}` `{concepto, monto}`; `DELETE /api/planillas/{id}/bonos/{bono_id}` (borra por id **ya leído**). 400 `monto_invalido` (≤ 0 o más de 2 decimales), `concepto_invalido`; 404 persona fuera de la planilla; 409 `planilla_cerrada`.
- `POST /api/planillas/{id}/cerrar` (rrhh): en una transacción, bloquea la planilla, **recalcula**, verifica y guarda la copia de `configuracion` y el `saldo_vacaciones` de cada recibo (`saldo::servicio::saldo_de`). 409 `aun_no_se_puede_cerrar` (hoy < fin), `faltan_datos` (con `{sin_salario, sin_departamento}` en el cuerpo, campo `detalle`), `planilla_cerrada`.
- **Tardíos** (en el recolector, al generar o recalcular una quincena Q): un día de solicitud o incidencia, o un tramo, con fecha en una quincena **cerrada** anterior a Q y posterior o igual a la primera quincena de la app, que **no** está en `origenes_linea` de ninguna planilla cerrada → `AjusteQuincenaAnterior` (concepto según su clase, quincena de origen), calculado con los valores actuales. Vacaciones y permisos **con goce** tardíos: origen con `con_efecto = false` y **sin** monto.
- `GET /api/catalogos/planilla` y `PUT /api/catalogos/planilla` (rrhh) con `ConfiguracionPlanilla` completa; valida con `ConfiguracionPlanilla::validar`; audita antes/después. Se lee de `configuracion` clave `planilla` (si no existe, `Default`).

- [x] **Step 1: Pruebas de integración** (`api/tests/planilla_cierre.rs`): `bono_entra_gravable_y_con_detalle`, `editar_y_quitar_bono`, `bono_invalido_400`, `bono_a_persona_fuera_404`, `cerrar_copia_valores_y_saldo`, `cerrada_no_cambia_con_salario_horario_ni_parametros` (Review Focus 4), `cerrar_antes_del_fin_409`, `cerrar_sin_salario_409_con_lista`, `bono_tras_cerrar_409`, `recalcular_cerrada_409`, `dos_cierres_a_la_vez_solo_uno` (concurrencia), `tras_cerrar_se_genera_la_siguiente`, `tardio_ausencia_se_descuenta_en_la_siguiente`, `tardio_horas_extra_se_paga_en_la_siguiente`, `tardio_vacaciones_sin_efecto_en_dinero`, `tardio_no_se_cobra_dos_veces` (la tercera quincena ya no lo trae), `antes_de_la_primera_quincena_no_cuenta`, `parametros_leer_guardar_y_validar`, `parametros_solo_rrhh`, `cierre_y_bonos_se_auditan`.
- [x] **Step 2: Ver que fallan. Step 3: Implementar. Step 4:** `cargo test` y clippy.
- [x] **Step 5: Commit** — `feat(api): bonos, cierre inmutable, ajustes de quincena anterior y parámetros`.

### Task 4: API — XIII mes y Mis recibos

**Files:** Create `api/src/planilla/decimo_servicio.rs`, `api/src/recibos/{mod,servicio,rutas}.rs`, `api/tests/{decimo,recibos}.rs`; Modify `api/src/planilla/rutas.rs`, `api/src/{lib,app}.rs`.

**Interfaces (produce):**
- `POST /api/planillas/decimo` (rrhh) `{anio, partida: 1|2|3}` → 201 `PlanillaDetalle` (tipo `decimo`; mismo `GET`, `recalcular`, `cerrar` y `recibos/{persona_id}` que la quincena; sin bonos → 409 `no_admite_bonos`). 400 `partida_futura` (inicio > hoy). Puede haber un borrador de XIII a la vez que uno de quincena.
- Devengado por quincena del período: cerrada → `total_ingresos − total_descuentos` de su recibo (0 si no tenía recibo); anterior a la primera quincena de la app → `r2(salario/2 × dias_pagables / dias_por_quincena)` con `estimado = true`; posterior y no cerrada → 0 y la etiqueta en `avisos.quincenas_sin_cerrar`. No entra quien tenga devengado total 0.
- Cerrar un XIII: 409 `quincenas_sin_cerrar` si el aviso no está vacío; 409 `aun_no_se_puede_cerrar` si hoy < fin.
- `GET /api/recibos/mios` (colaborador, supervisor, rrhh) → `[{id, planilla: {tipo, etiqueta, inicio, fin}, neto, cerrada_en}]` solo de planillas **cerradas**, recientes primero. `GET /api/recibos/{id}` → `Recibo` (mismo DTO de la Tarea 2), 404 si no es propio o la planilla no está cerrada.

- [x] **Step 1: Pruebas de integración:** `decimo_con_quincenas_cerradas` (8 × 440 → 293.33, CSS 21.27), `decimo_estima_antes_de_la_app` (marca "estimado"), `decimo_incluye_horas_extra_bonos_y_ajustes`, `decimo_no_cierra_con_quincenas_abiertas`, `decimo_cierra_y_queda_inmutable` (partida 2 de 2026), `decimo_no_admite_bonos`, `decimo_futuro_400`, `decimo_solo_rrhh`, `mis_recibos_solo_cerrados_y_propios`, `recibo_ajeno_404`, `gerencia_y_admin_no_tienen_recibos` (403).
- [x] **Step 2: Ver que fallan. Step 3: Implementar. Step 4:** `cargo test` y clippy.
- [x] **Step 5: Commit** — `feat(api): planilla del XIII mes y mis recibos`.

### Task 5: Stitch — pantallas del XIII mes (Opus)

**Files:** ninguno del repo; proyecto Stitch `projects/8367461626299156801`.

- [x] **Step 1:** Generar con el sistema de diseño del proyecto (Plus Jakarta Sans, `#1B365D`, `#00A896`, bento, esquinas rectas, barra superior) **"Planilla de XIII mes – Escritorio"** (selector de partida, tarjetas de totales, aviso de quincenas sin cerrar, tabla por persona con devengado, ÷12, CSS 7.25 % y neto, botones Generar/Recalcular, Cerrar y CSV) y **"Recibo de XIII mes – Escritorio"** (encabezado de empresa y persona, tabla de las 8 quincenas con su devengado y la marca *estimado*, total ÷ 12, deducciones, neto, botón Descargar PDF). Sin ACH, QR ni MITRADEL.
- [x] **Step 2:** Revisar las capturas; anotar en este plan los ids de pantalla para las Tareas 6 y 7.

### Task 6: Web — pantalla Planilla (RRHH), bonos, CSV y parámetros

**Files:** Create `app/lib/descargas/{guardar_archivo,guardar_archivo_web,guardar_archivo_otro}.dart`, `app/lib/planilla/{planilla_api,planilla_actual,pantalla_planilla,tabla_planilla,detalle_recibo_rrhh,dialogo_bono,csv_planilla}.dart`, `app/lib/catalogos/formulario_parametros_planilla.dart`, `app/test/planilla/…`; Modify `navegacion/{rutas,barra_superior}.dart`, `catalogos/pantalla_catalogos.dart`, `mi_portal/duracion_solicitud.dart`, `pubspec.yaml` (`web`).

**Interfaces (produce):**
- `abstract class GuardarArchivo { Future<void> guardar(String nombre, List<int> bytes, String tipoMime); }` y `final guardarArchivoProvider` (web: Blob + enlace de `package:web`; otras plataformas: `UnsupportedError` por ahora). Las pruebas lo reemplazan por un falso.
- `PlanillaApi { listar(tipo), generarQuincena(anio, mes, mitad), generarDecimo(anio, partida), detalle(id), recalcular(id), cerrar(id), recibo(id, personaId), agregarBono(id, personaId, concepto, monto), editarBono(...), quitarBono(...), parametros(), guardarParametros(...) }`, `class PlanillaDetalle`, `class ReciboPlanilla`, `class LineaRecibo` (montos como `String`).
- `String csvDePlanilla(PlanillaDetalle p)` en `csv_planilla.dart` (pura): BOM, coma, columnas `Cedula,Nombre,Departamento,Salario,Dias`, luego una por cada clase de `conceptos` en el orden de `ClaseLinea` (solo las que aparecen en alguna fila; vale para quincena y XIII), luego `Ingresos,Descuentos,Deducciones,Neto,Estado,Advertencias`; comillas dobles cuando hace falta; prefijo `'` para celdas de texto que empiecen con `=`, `+`, `-`, `@`, tabulador o retorno.
- Ruta `/planilla` solo RRHH; menú: desplegable **Planilla** con *Planilla quincenal* y *Mis recibos* (la Tarea 7 agrega este último). `duracionDeSolicitud`: `'1 hora'` en singular.

**Pantalla** (Stitch "Pre-nómina"): selector de quincena y *Generar*; tarjetas Ingresos, Descuentos, Deducciones de ley, Neto; avisos (sin salario, sin departamento, neto negativo); tabla con filtro por nombre o departamento; clic en una fila → detalle con líneas, "N registros" desplegable, bonos con *Agregar/Editar/Quitar*; *Recalcular*, *Cerrar* (diálogo de confirmación, muestra `faltan_datos`) y *Descargar CSV*. Cerrada: sin botones de cambio y con el sello "Cerrada". Catálogos: sección **Parámetros de planilla** (CSS, SE, tabla ISR, XIII, empresa).

- [x] **Step 1: Pruebas:** `csv_escapa_formulas_y_comas` (unitaria: `=SUMA(A1)` → `'=SUMA(A1)`, `Pérez, Ana` entre comillas, BOM al inicio), `genera_y_muestra_totales_y_avisos`, `filtra_por_nombre`, `detalle_muestra_lineas_y_registros`, `agregar_bono_recalcula`, `bono_invalido_muestra_error`, `cerrar_pide_confirmacion_y_bloquea_cambios`, `cerrar_con_faltan_datos_muestra_la_lista`, `descargar_csv_usa_guardar_archivo`, `parametros_guardan_y_validan`, `solo_rrhh_ve_planilla`, `un_permiso_de_una_hora_dice_1_hora`, `sin_desbordes_a_360_y_1280_px`, `error_al_cargar_con_reintentar`.
- [x] **Step 2: Ver que fallan. Step 3: Implementar. Step 4:** `flutter test` y `flutter analyze`.
- [x] **Step 5: Commit** — `feat(app): planilla quincenal con bonos, CSV y parámetros`.

### Task 7: Web — XIII mes, Mis recibos y PDF

**Files:** Create `app/lib/planilla/pestana_decimo.dart`, `app/lib/recibos/{recibos_api,pantalla_mis_recibos,vista_recibo,pdf_recibo}.dart`, `app/test/recibos/…`; Modify `pantalla_planilla.dart`, `navegacion/…`, `pubspec.yaml` (`pdf`, `printing`).

**Interfaces (produce):**
- `RecibosApi { mios(), recibo(id) }`; ruta `/recibos` para `rolesQueSolicitan`.
- `Future<Uint8List> pdfDeRecibo(ReciboPlanilla r, {required ByteData fuente})` (pura: recibe la fuente Plus Jakarta Sans de los assets para tildes y ñ). Contenido del anexo §5.9; XIII: la tabla de 8 quincenas con *estimado*. Descargar con `guardarArchivo` (`recibo-<etiqueta>.pdf`).
- `VistaRecibo` (Stitch "Recibo Digital de Pago" y "Recibo de XIII mes"): reutilizada por *Mis recibos* y por el detalle de RRHH de una planilla cerrada.
- Pestaña **XIII mes** en Planilla: selector de partida, *Generar*, aviso de quincenas sin cerrar, tabla y *Cerrar*, *CSV* (mismas piezas de la Tarea 6, sin bonos).

- [x] **Step 1: Pruebas:** `pdf_contiene_persona_totales_y_neto` (extraer el texto del PDF o probar el modelo intermedio que se dibuja), `pdf_de_decimo_lista_las_quincenas`, `mis_recibos_lista_y_abre`, `descargar_pdf_usa_guardar_archivo`, `pestana_decimo_genera_y_avisa_quincenas_abiertas`, `vista_recibo_con_bonos_y_ajustes`, `gerencia_y_admin_sin_mis_recibos`, `sin_desbordes_a_360_y_1280_px`.
- [x] **Step 2: Ver que fallan. Step 3: Implementar. Step 4:** `flutter test` y `flutter analyze`.
- [x] **Step 5: Commit** — `feat(app): XIII mes, mis recibos y recibo en PDF`.

### Task 8: QA de punta a punta, documentación y verificación final

**Files:** Create `QA/pruebas/10-planilla.spec.ts`; Modify `QA/ayudas/*`, `QA/README.md`, `README.md`, diseño §6.6 (remitir al anexo), `MEMORY.md`.

- [x] **Step 1: Recorrido 10:** RRHH genera una quincena pasada con registros decididos (insertados por la ayuda de QA), revisa una persona y su trazabilidad, agrega un bono, descarga el CSV, cierra; la colaboradora ve su recibo en *Mis recibos* y descarga el PDF; RRHH genera la siguiente y ve un ajuste tardío; genera un XIII de una partida pasada; Gerencia no ve *Planilla*.
- [x] **Step 2: Suite completa:** `.\QA\correr.ps1` (01–10), `cargo test`, clippy, `cargo deny`, `flutter test` y `flutter analyze`.
- [x] **Step 3:** documentos, casillas de la issue #7 y de la #10 (CSS e ISR del XIII, bonos sin ISR), `MEMORY.md` y PR con `Closes #7`, **sin fusionar**.
- [x] **Step 4: Commit** — `test(qa): recorrido 10 de planilla y documentos al día`.
