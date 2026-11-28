# Rebanada 1 — Organización: Plan de implementación

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** RRHH crea departamentos, les asigna supervisor, configura sus dos límites y su horario base; administra los feriados (los fijos de Panamá vienen precargados) y los catálogos (tipos de permiso, motivos de ausencia/tardanza y recargos de horas extra). El Admin asigna el departamento de cada usuario.

**Architecture:** Tres módulos nuevos en la API con las mismas capas que `usuarios/` (rutas → servicio → repo, DTO aparte del modelo): `departamentos/`, `feriados/` y `catalogos/`. Las reglas puras (días laborables, horario en bloques de 30 min, límites, regla 11, validación de recargos) van en archivos sin SQL ni HTTP para probarlas con pruebas unitarias; el horario reutiliza `horas_extra::validar_horario` (máximo legal por tipo de jornada). En Flutter, una carpeta por módulo con `*_api.dart` → notifier de Riverpod → pantalla, igual que `usuarios/`.

**Tech Stack:** el mismo de la rebanada 0 (Axum 0.8, SQLx 0.8 sin macros `query!`, chrono, rust_decimal, MariaDB 11.4, Flutter web con Riverpod 3 y go_router, Playwright en `QA/`). **No se agrega ninguna dependencia.**

**Spec:** [docs/superpowers/specs/2026-11-26-gestio-libre-design.md](../specs/2026-11-26-gestio-libre-design.md) — §5, §6.1, §6.3 (reglas 11 y valor por defecto 1), §6.4, §6.7 (cambio de horario y de supervisor), §6.8. Hoja de ruta: [2026-11-26-hoja-de-ruta.md](2026-11-26-hoja-de-ruta.md). Issue: #2.

## Global Constraints

- Todas las Global Constraints de la [rebanada 0](2026-11-26-rebanada-0-base.md) siguen vigentes: código y mensajes en español, identificadores sin tildes, patrón nombrado en el comentario de cabecera de cada archivo, comentario de una línea en cada función pública, SQL solo con `.bind()`, errores `{"error", "mensaje"}`, CSRF `X-Gestio: 1`, Rust compilado y probado **dentro de Docker** (`docker compose run --rm rust cargo …` con `docker compose up -d mariadb`).
- **No se modifica `api/migrations/0001_base.sql`** (SQLx guarda su checksum); todo cambio de esquema va en `0002_organizacion.sql`.
- **Fecha "hoy"** siempre en hora de Panamá con `fechas::hoy_en_panama()` (UTC−5 fija).
- **Horas** en JSON como texto `"HH:MM"` (24 h). **Días laborables** en JSON como lista de códigos `["lun","mar","mie","jue","vie","sab","dom"]`; en la base, el mismo texto separado por comas (`"lun,mar,mie,jue,vie"`).
- **Límites:** enteros de **1 a 999**; un departamento nuevo nace con **1 y 1** (§6.3).
- **Horario por defecto** de un departamento nuevo: `lun–vie`, `08:00–17:00`, almuerzo **60** min (8 h, jornada diurna).
- **Textos** (nombres de departamento, feriado, tipo de permiso, motivo): `trim`, 1 a **80** caracteres; únicos sin distinguir mayúsculas (lo garantiza la intercalación `utf8mb4_unicode_ci` + `UNIQUE`, no una consulta previa).
- **Permisos:** escriben solo `rrhh` (departamentos, límites, horario, feriados, catálogos, recargos). El `admin` asigna departamento a los usuarios (pantalla Usuarios). Lectura de departamentos: `rrhh`, `admin`, `gerencia`. Lectura de feriados, tipos de permiso y motivos: cualquier sesión (los usan el calendario y los formularios de las rebanadas 2–5); quien no es `rrhh` solo recibe los **activos**.
- **Auditoría** en la misma transacción que el cambio, con `valor_anterior`/`valor_nuevo`. Acciones exactas: `departamento_creado`, `departamento_editado`, `limites_cambiados`, `horario_cambiado`, `supervisor_quitado`, `feriado_creado`, `feriado_editado`, `tipo_permiso_creado`, `tipo_permiso_editado`, `motivo_creado`, `motivo_editado`, `recargos_cambiados`.
- **Orden de bloqueo** (evita deadlocks): cuando una transacción toca un usuario y un departamento, bloquea **primero la fila del usuario y después la del departamento**.
- **Rama:** `rebanada-1-organizacion`; un commit por tarea seguido de `git push`; al final PR a `main` con **"Closes #2"**.
- Una tarea a la vez: al terminar cada tarea se para y Gabriel la revisa.

## Review Focus

1. **El supervisor de un departamento cambia de departamento, deja de ser supervisor o se desactiva:** el departamento debe quedar sin supervisor (y auditarse `supervisor_quitado`), nunca apuntando a alguien que ya no lo lidera. → Prueba en Tarea 3.
2. **Nombres repetidos con otra forma** (`"Ventas"` y `"  ventas "`; feriado en una fecha que ya existe, también al **editar** uno hacia la fecha de otro): 409 con mensaje claro, nunca 500. → Pruebas en Tareas 2 y 4.
3. **Horario nocturno que cruza medianoche** (`22:00–06:00`, almuerzo 60 → 7 h nocturna, válido; `21:00–06:00`, almuerzo 60 → 8 h, excede el máximo de 7) y horas fuera de bloque (`08:15`): aceptar o rechazar con el mensaje del máximo legal. → Pruebas en Tarea 1.
4. **Límite 0, negativo o texto** en `PUT …/limites`: 400 (`limite_invalido` o `cuerpo_invalido`), nunca 500 ni un límite 0 que bloquee a todo el departamento. → Prueba en Tarea 2.
5. **Departamento inexistente al asignarlo a un usuario** (`departamento_id: 9999`): 400 `departamento_inexistente`, no el error 1452 de la clave foránea como 500. → Prueba en Tarea 3.

## Decisiones de este plan (para que Gabriel las revise)

- **Regla 11 (no bajar un límite por debajo de lo aprobado):** la regla pura y su mensaje quedan hechos y probados en esta rebanada (Tarea 1), y el servicio ya la llama (Tarea 2). La **consulta** que cuenta las aprobaciones futuras (`repo::ocupacion_aprobada_futura`) devuelve listas vacías porque la tabla de solicitudes nace en la rebanada 2; **la rebanada 2 la completa** y agrega la prueba de integración. Es la única pieza a medias, a propósito.
- **Horario con vigencia:** cada cambio de horario se guarda como una fila nueva `vigente_desde = hoy` (si ya hubo un cambio hoy, se reemplaza). Así se cumple §6.7 ("se aplica desde la fecha del cambio"): las rebanadas siguientes piden `horario_vigente(departamento, fecha)`.
- **El tipo de jornada no se guarda:** se deduce de la entrada y la salida con `deducir_tipo_jornada` cada vez (sin datos duplicados que puedan contradecirse).
- **El supervisor debe pertenecer ya al departamento** que va a liderar (el Admin lo ubica primero). Si después cambia de departamento, de rol o se desactiva, el departamento se queda sin supervisor automáticamente (sus solicitudes irán directo a RRHH, D-03).
- **Departamento "Recursos Humanos"** precargado por la migración (§5), y los usuarios `rrhh` existentes sin departamento quedan en él.
- **Catálogos precargados** [Propuesta, RRHH los cambia]: tipos de permiso *Cita médica, Matrimonio, Duelo, Cumpleaños, Maternidad, Incapacidad CSS* (con goce) y *Trámite personal* (sin goce); motivos *Enfermedad, Cita médica, Emergencia familiar, Problema de transporte, Trámite personal*. "Otro" con texto libre no es una fila del catálogo: lo agrega el formulario de la rebanada 5.
- **Recargos:** se guardan como JSON en la tabla `configuracion` (clave `recargos_horas_extra`). Si no hay fila, se usa `ConfiguracionRecargos::default()`: los valores de fábrica viven en un solo lugar (Rust).
- No hay borrado de departamentos, feriados ni catálogos: se renombran o se desactivan (la auditoría y los registros futuros los referencian).

---

## Estructura de archivos

```
api/migrations/0002_organizacion.sql   departamentos, horarios_base, feriados, tipos_permiso,
                                       motivos_incidencia, configuracion, FK usuarios→departamentos, precargas
api/src/fechas.rs                      hoy_en_panama()
api/src/departamentos/mod.rs
api/src/departamentos/reglas.rs        PURO: días laborables, horario en bloques, límites, regla 11
api/src/departamentos/modelo.rs        filas y DTO
api/src/departamentos/repo.rs          SQL de departamentos y horarios_base
api/src/departamentos/servicio.rs      reglas con transacción y auditoría
api/src/departamentos/rutas.rs         /api/departamentos/*
api/src/feriados/{mod,modelo,repo,servicio,rutas}.rs
api/src/catalogos/{mod,modelo,repo,servicio,rutas}.rs
api/src/catalogos/recargos.rs          PURO: validar_configuracion_recargos
api/src/usuarios/{modelo,repo,servicio}.rs   (modificar) departamento nullable, FK, quitar supervisor
api/src/horas_extra/jornada.rs         (modificar) TipoJornada::codigo()
api/src/{lib,app}.rs                   (modificar) registrar módulos y rutas
api/tests/{departamentos,feriados,catalogos}.rs, api/tests/usuarios.rs (agregar casos)
app/lib/departamentos/{departamentos_api,lista_departamentos,pantalla_departamentos,
                       formulario_departamento,dialogo_limites,dialogo_horario}.dart
app/lib/feriados/{feriados_api,pantalla_feriados,formulario_feriado}.dart
app/lib/catalogos/{catalogos_api,pantalla_catalogos,formulario_catalogo,formulario_recargos}.dart
app/lib/navegacion/{rutas,barra_superior}.dart, app/lib/usuarios/*.dart   (modificar)
app/test/{departamentos,feriados,catalogos}/…_test.dart
QA/pruebas/04-organizacion-rrhh.spec.ts, QA/ayudas/pantallas.ts (agregar objetos de página)
```

---

### Task 1: Esquema de organización y reglas puras ✓

**Files:**
- Create: `api/migrations/0002_organizacion.sql`, `api/src/fechas.rs`, `api/src/departamentos/mod.rs`, `api/src/departamentos/reglas.rs`, `api/tests/organizacion_esquema.rs`
- Modify: `api/src/lib.rs` (agregar `pub mod fechas; pub mod departamentos;`), `api/src/horas_extra/jornada.rs` (agregar `codigo()`)

**Interfaces:**
- Produces:
  - Tablas (todas `ENGINE=InnoDB`, `utf8mb4_unicode_ci`, fechas `DATETIME(3)` UTC):
    - `departamentos(id BIGINT UNSIGNED PK, nombre VARCHAR(80) UNIQUE, supervisor_id BIGINT UNSIGNED NULL UNIQUE FK→usuarios, limite_por_dia INT UNSIGNED NOT NULL DEFAULT 1, limite_por_hora INT UNSIGNED NOT NULL DEFAULT 1, creado_en, actualizado_en)`
    - `horarios_base(id PK, departamento_id FK NOT NULL, vigente_desde DATE NOT NULL, dias_laborables VARCHAR(27) NOT NULL, hora_entrada TIME NOT NULL, hora_salida TIME NOT NULL, almuerzo_minutos SMALLINT UNSIGNED NOT NULL DEFAULT 60, creado_en, UNIQUE(departamento_id, vigente_desde))`
    - `feriados(id PK, fecha DATE UNIQUE, nombre VARCHAR(80), activo BOOL DEFAULT TRUE, precargado BOOL DEFAULT FALSE, creado_en, actualizado_en)`
    - `tipos_permiso(id PK, nombre VARCHAR(80) UNIQUE, con_goce_por_defecto BOOL NOT NULL, activo BOOL DEFAULT TRUE, creado_en, actualizado_en)`
    - `motivos_incidencia(id PK, nombre VARCHAR(80) UNIQUE, activo BOOL DEFAULT TRUE, creado_en, actualizado_en)`
    - `configuracion(clave VARCHAR(64) PK, valor JSON NOT NULL, actualizado_en)`
    - `ALTER TABLE usuarios ADD CONSTRAINT fk_usuarios_departamento FOREIGN KEY (departamento_id) REFERENCES departamentos (id)`
  - Precargas: departamento `Recursos Humanos` con horario `lun,mar,mie,jue,vie` 08:00–17:00 almuerzo 60 `vigente_desde = '2026-01-01'`; `UPDATE usuarios SET departamento_id = <RRHH> WHERE rol = 'rrhh' AND departamento_id IS NULL`; los 20 feriados con `precargado = TRUE` (2026 y 2027): 01-01 *Año Nuevo*, 01-09 *Día de los Mártires*, 05-01 *Día del Trabajo*, 11-03 *Separación de Panamá de Colombia*, 11-05 *Consolidación de la Separación (Colón)*, 11-10 *Primer Grito de Independencia*, 11-28 *Independencia de Panamá de España*, 12-08 *Día de las Madres*, 12-20 *Día de Duelo Nacional*, 12-25 *Navidad*; los tipos de permiso y motivos de "Decisiones de este plan".
  - `fechas::hoy_en_panama() -> chrono::NaiveDate` y `fechas::zona_panama() -> chrono::FixedOffset` (UTC−5).
  - `TipoJornada::codigo(self) -> &'static str`: `"diurna"`, `"mixta_iniciada_de_dia"`, `"mixta_iniciada_de_noche"`, `"nocturna"`.
  - En `departamentos::reglas`:
    - `dias_desde_codigos(codigos: &[String]) -> Result<Vec<Weekday>, ErrorApi>` — ordena lunes→domingo; vacío, código desconocido o repetido → 400 `dias_laborables_invalidos`.
    - `dias_a_codigos(dias: &[Weekday]) -> Vec<String>` y `dias_a_texto(dias: &[Weekday]) -> String` (`"lun,mar"`), `dias_desde_texto(texto: &str) -> Vec<Weekday>` (para leer la base; ignora vacíos).
    - `hora_desde_texto(texto: &str) -> Result<NaiveTime, ErrorApi>` (`"%H:%M"`; si no → 400 `hora_invalida`) y `hora_a_texto(hora: NaiveTime) -> String`.
    - `validar_horario_base(dias: &[Weekday], entrada: NaiveTime, salida: NaiveTime, almuerzo_minutos: u32) -> Result<TipoJornada, ErrorApi>` — días no vacíos; entrada y salida en minuto `:00` o `:30` (si no → 400 `horario_fuera_de_bloques`); almuerzo 0–180 (si no → 400 `almuerzo_invalido`); después delega en `horas_extra::validar_horario`.
    - `pub const LIMITE_MINIMO: u32 = 1; pub const LIMITE_MAXIMO: u32 = 999;` y `validar_limites(por_dia: u32, por_hora: u32) -> Result<(), ErrorApi>` → 400 `limite_invalido`.
    - `pub struct OcupacionDia { pub fecha: NaiveDate, pub personas: u32 }`, `pub struct OcupacionFranja { pub fecha: NaiveDate, pub inicio: NaiveTime, pub personas: u32 }`.
    - `validar_baja_de_limites(por_dia: u32, por_hora: u32, dias: &[OcupacionDia], franjas: &[OcupacionFranja]) -> Result<(), ErrorApi>` → 409 `limite_menor_que_aprobado` si alguna ocupación supera el límite nuevo. Mensaje exacto: `"No puedes bajar el límite: ya hay más personas aprobadas en: 03/12/2026 (2 personas), 04/12/2026 10:00 (3 personas)."` — primero los días, luego las franjas, cada grupo ordenado por fecha (y hora).

- [x] **Step 1: Pruebas unitarias en `reglas.rs` (`#[cfg(test)] mod pruebas`)**

```rust
#[test] fn dias_se_ordenan_y_validan() {
    assert_eq!(dias_desde_codigos(&s(&["vie","lun"])).unwrap(), vec![Weekday::Mon, Weekday::Fri]);
    for malos in [vec![], s(&["lunes"]), s(&["lun","lun"])] {
        assert!(matches!(dias_desde_codigos(&malos), Err(ErrorApi::Validacion { codigo: "dias_laborables_invalidos", .. })));
    }
    assert_eq!(dias_a_texto(&[Weekday::Mon, Weekday::Tue]), "lun,mar");
    assert_eq!(dias_desde_texto("lun,mar"), vec![Weekday::Mon, Weekday::Tue]);
}
#[test] fn horario_diurno_por_defecto_es_valido() { assert_eq!(validar_horario_base(&lun_vie(), h("08:00"), h("17:00"), 60).unwrap(), TipoJornada::Diurna); }
#[test] fn horario_nocturno_que_cruza_medianoche() {
    assert_eq!(validar_horario_base(&lun_vie(), h("22:00"), h("06:00"), 60).unwrap(), TipoJornada::Nocturna);
    assert!(matches!(validar_horario_base(&lun_vie(), h("21:00"), h("06:00"), 60), Err(ErrorApi::Validacion { codigo: "horario_excede_maximo_legal", .. })));
}
#[test] fn horario_fuera_de_bloques_y_almuerzo_invalido() {
    assert!(matches!(validar_horario_base(&lun_vie(), h("08:15"), h("17:00"), 60), Err(ErrorApi::Validacion { codigo: "horario_fuera_de_bloques", .. })));
    assert!(matches!(validar_horario_base(&lun_vie(), h("08:00"), h("17:00"), 181), Err(ErrorApi::Validacion { codigo: "almuerzo_invalido", .. })));
    assert!(matches!(validar_horario_base(&[], h("08:00"), h("17:00"), 60), Err(ErrorApi::Validacion { codigo: "dias_laborables_invalidos", .. })));
}
#[test] fn hora_en_texto() { assert_eq!(hora_a_texto(hora_desde_texto("07:30").unwrap()), "07:30"); assert!(hora_desde_texto("7h").is_err()); }
#[test] fn limites_entre_1_y_999() { assert!(validar_limites(1, 999).is_ok()); assert!(validar_limites(0, 1).is_err()); assert!(validar_limites(1, 1000).is_err()); }
#[test] fn bajar_limite_con_aprobaciones_lista_los_conflictos() {
    let dias = [OcupacionDia { fecha: f("2026-12-04"), personas: 1 }, OcupacionDia { fecha: f("2026-12-03"), personas: 2 }];
    let franjas = [OcupacionFranja { fecha: f("2026-12-04"), inicio: h("10:00"), personas: 3 }];
    let Err(ErrorApi::Conflicto { codigo, mensaje }) = validar_baja_de_limites(1, 2, &dias, &franjas) else { panic!() };
    assert_eq!(codigo, "limite_menor_que_aprobado");
    assert_eq!(mensaje, "No puedes bajar el límite: ya hay más personas aprobadas en: 03/12/2026 (2 personas), 04/12/2026 10:00 (3 personas).");
    assert!(validar_baja_de_limites(2, 3, &dias, &franjas).is_ok());
}
```

Y en `jornada.rs`: `codigo_de_cada_tipo_de_jornada` (los 4 valores exactos).

- [x] **Step 2: Correr y ver que fallan** — `docker compose run --rm rust cargo test --lib departamentos::reglas` → no compila (funciones inexistentes).

- [x] **Step 3: Implementar `fechas.rs`, `reglas.rs` y `TipoJornada::codigo`** según las Interfaces.

- [x] **Step 4: Prueba de integración del esquema en `api/tests/organizacion_esquema.rs`** (`#[sqlx::test]` aplica las migraciones):
  - `migracion_precarga_feriados_de_2026_y_2027`: `SELECT COUNT(*) FROM feriados WHERE precargado` = 20 y existe `2026-12-20` con nombre `Día de Duelo Nacional`.
  - `migracion_precarga_recursos_humanos_con_horario`: hay un departamento `Recursos Humanos` con límites 1/1 y un horario `lun,mar,mie,jue,vie` 08:00:00–17:00:00.
  - `usuario_con_departamento_inexistente_falla_por_clave_foranea`: `UPDATE usuarios SET departamento_id = 9999` sobre un usuario creado con `comun::crear_usuario` → error de base de datos número 1452.

- [x] **Step 5: Correr todo** — `docker compose run --rm rust cargo test` → PASS (incluidas las pruebas de la rebanada 0); `docker compose run --rm rust sh -c "rustup component add clippy && cargo clippy --all-targets -- -D warnings"` sin avisos.

- [x] **Step 6: Commit y push**

```bash
git add api/migrations/0002_organizacion.sql api/src/fechas.rs api/src/departamentos api/src/lib.rs api/src/horas_extra/jornada.rs api/tests/organizacion_esquema.rs
git commit -m "feat(organizacion): esquema, feriados precargados y reglas puras de horario y límites"
git push
```

---

### Task 2: API de departamentos (supervisor, límites y horario) ✓

**Files:**
- Create: `api/src/departamentos/{modelo,repo,servicio,rutas}.rs`, `api/tests/departamentos.rs`
- Modify: `api/src/departamentos/mod.rs`, `api/src/app.rs` (`.merge(departamentos::rutas::rutas())`)

**Interfaces:**
- Consumes: todo lo de `departamentos::reglas` y `fechas::hoy_en_panama` (Tarea 1); `exigir_rol`, `UsuarioActual`, `ip_cliente`, `CuerpoJson`, `RutaJson`, `auditoria::registrar`.
- Produces (JSON; las horas como `"HH:MM"`):
  - `HorarioBasePublico { dias_laborables: Vec<String>, hora_entrada: String, hora_salida: String, almuerzo_minutos: u32, tipo_jornada: String /* codigo() */, horas_efectivas: Decimal, vigente_desde: NaiveDate }`
  - `SupervisorResumen { id: u64, nombre_completo: String }`
  - `DepartamentoPublico { id, nombre, supervisor: Option<SupervisorResumen>, limite_por_dia: u32, limite_por_hora: u32, horario: HorarioBasePublico, cantidad_personas: u64 /* usuarios activos del departamento */ }`
  - Entradas: `NuevoDepartamento { nombre }`, `CambiosDepartamento { nombre: String, supervisor_id: Option<u64> }` (reemplazo completo: `null` = sin supervisor), `NuevosLimites { limite_por_dia: u32, limite_por_hora: u32 }`, `NuevoHorario { dias_laborables: Vec<String>, hora_entrada: String, hora_salida: String, almuerzo_minutos: u32 }`.
  - Rutas:
    | Método y ruta | Roles | Respuesta |
    |---|---|---|
    | `GET /api/departamentos` | rrhh, admin, gerencia | `Vec<DepartamentoPublico>` ordenado por nombre |
    | `POST /api/departamentos` | rrhh | 201 `DepartamentoPublico` (límites 1/1, horario por defecto vigente desde hoy) |
    | `PUT /api/departamentos/{id}` | rrhh | `DepartamentoPublico` |
    | `PUT /api/departamentos/{id}/limites` | rrhh | `DepartamentoPublico` |
    | `PUT /api/departamentos/{id}/horario` | rrhh | `DepartamentoPublico` |
    | `GET /api/departamentos/{id}/candidatos-supervisor` | rrhh | `Vec<SupervisorResumen>`: usuarios activos con rol `supervisor` de ese departamento |
  - Filas: `Departamento { id, nombre, supervisor_id: Option<u64>, limite_por_dia: u32, limite_por_hora: u32, creado_en, actualizado_en }` y `HorarioBaseFila { departamento_id: u64, vigente_desde: NaiveDate, dias_laborables: String, hora_entrada: NaiveTime, hora_salida: NaiveTime, almuerzo_minutos: u16 }` (`sqlx::FromRow`).
  - `repo::horario_vigente(ejecutor, departamento_id: u64, fecha: NaiveDate) -> Result<Option<HorarioBaseFila>, ErrorApi>` (`vigente_desde <= fecha ORDER BY vigente_desde DESC LIMIT 1`) — la usan las rebanadas 2–6.
  - `repo::ocupacion_aprobada_futura(conexion, departamento_id: u64, desde: NaiveDate) -> Result<(Vec<OcupacionDia>, Vec<OcupacionFranja>), ErrorApi>`: en esta rebanada devuelve `(vec![], vec![])` con el comentario `// La tabla de solicitudes nace en la rebanada 2; allí se completa esta consulta.`
  - `repo::quitar_supervisor(conexion, usuario_id: u64) -> Result<Option<u64>, ErrorApi>`: si ese usuario lidera un departamento, pone `supervisor_id = NULL` y devuelve el id del departamento (lo usa la Tarea 3).
- Reglas del servicio:
  - Nombre: 1–80 tras `trim` (400 `nombre_invalido`); repetido → 409 `departamento_duplicado` ("Ya existe un departamento con ese nombre.") traduciendo el error 1062.
  - Supervisor (si no es `null`): bloquear **primero** la fila del usuario y **después** la del departamento (`FOR UPDATE`). No existe o inactivo → 400 `supervisor_invalido`; rol distinto de `supervisor` → 400 `no_es_supervisor`; `departamento_id` distinto → 409 `supervisor_de_otro_departamento` ("Primero asigna a esta persona al departamento."); 1062 sobre `supervisor_id` → 409 `supervisor_ocupado`.
  - Límites: `validar_limites`, luego `ocupacion_aprobada_futura(…, hoy_en_panama())` y `validar_baja_de_limites`.
  - Horario: `dias_desde_codigos` + `hora_desde_texto` + `validar_horario_base`; guardar con `INSERT … ON DUPLICATE KEY UPDATE` sobre `(departamento_id, hoy)`.
  - Departamento inexistente → 404. Cada cambio audita (entidad `departamento`) solo los campos que cambiaron; sin cambios, sin evento.

- [x] **Step 1: Pruebas de integración en `api/tests/departamentos.rs`** (ayudante local `rrhh_con_sesion` como `admin_con_sesion` de `usuarios.rs`):
  - `rrhh_crea_departamento_con_valores_por_defecto`: POST `{"nombre":"  Ventas "}` → 201, `nombre == "Ventas"`, límites 1/1, `horario.dias_laborables == ["lun","mar","mie","jue","vie"]`, `hora_entrada == "08:00"`, `tipo_jornada == "diurna"`, `horas_efectivas == "8"`; hay evento `departamento_creado`.
  - `nombre_repetido_sin_importar_mayusculas_da_409`: crear `"Ventas"` y luego `"ventas"` → 409 `departamento_duplicado`.
  - `solo_rrhh_escribe_y_admin_lee`: colaborador → GET 403; admin → GET 200 y POST 403.
  - `asignar_supervisor_valida_rol_y_departamento`: un `colaborador` → 400 `no_es_supervisor`; un `supervisor` de otro departamento → 409 `supervisor_de_otro_departamento`; un `supervisor` del departamento → 200 con `supervisor.nombre_completo`; `supervisor_id: null` → 200 con `supervisor == null`. (Ubicar usuarios en un departamento con `UPDATE usuarios SET departamento_id = ?` en la prueba.)
  - `candidatos_supervisor_solo_del_departamento`: devuelve solo supervisores activos de ese departamento.
  - `limites_validos_e_invalidos`: `{2,3}` → 200 y evento `limites_cambiados` con `valor_anterior == {"limite_por_dia":1,"limite_por_hora":1}`; `{0,1}` → 400 `limite_invalido`; `{-1,1}` y `{"dos",1}` → 400 `cuerpo_invalido`.
  - `horario_nocturno_valido_y_exceso_rechazado`: `22:00–06:00` almuerzo 60 → 200 `tipo_jornada == "nocturna"`, `vigente_desde == hoy`; `21:00–06:00` → 400 `horario_excede_maximo_legal`; `08:15` → 400 `horario_fuera_de_bloques`; dos cambios el mismo día dejan **una sola** fila de hoy en `horarios_base`.
  - `departamento_inexistente_da_404`: `PUT /api/departamentos/9999/limites` → 404.
- [x] **Step 2: Correr y ver que fallan** — `docker compose run --rm rust cargo test --test departamentos` → 404 en todas.
- [x] **Step 3: Implementar `modelo.rs`, `repo.rs`, `servicio.rs`, `rutas.rs`** y registrar las rutas en `app.rs`.
- [x] **Step 4: Correr todo** — `cargo test` y `cargo clippy --all-targets -- -D warnings` (dentro de Docker) → PASS.
- [x] **Step 5: Commit y push** — `feat(departamentos): API de departamentos, supervisor, límites y horario base`.

---

### Task 3: Usuarios dentro de departamentos ✓

**Files:**
- Modify: `api/src/usuarios/modelo.rs`, `api/src/usuarios/repo.rs`, `api/src/usuarios/servicio.rs`, `api/tests/usuarios.rs`

**Interfaces:**
- Consumes: `departamentos::repo::quitar_supervisor` (Tarea 2).
- Produces:
  - `CambiosUsuario.departamento_id: Option<Option<u64>>` con `#[serde(default, deserialize_with = "doble_opcion")]` (función privada de `modelo.rs`): campo ausente = no cambia; `null` = sin departamento; número = ese departamento.
  - `repo::traducir_error_de_unicidad` pasa a llamarse `traducir_error_de_base` y además traduce el error **1452** (clave foránea) a 400 `departamento_inexistente` ("El departamento elegido no existe."), en `insertar` y `actualizar`.
  - En `servicio::editar` y `servicio::desactivar`, después de bloquear la fila del usuario y dentro de la misma transacción: si el usuario cambia de departamento, deja de tener rol `supervisor` o se desactiva → `quitar_supervisor(&mut transaccion, id)`; si devuelve `Some(departamento_id)`, auditar `supervisor_quitado` (entidad `departamento`, `valor_anterior {"supervisor_id": id}`, `valor_nuevo {"supervisor_id": null}`).

- [x] **Step 1: Pruebas nuevas en `api/tests/usuarios.rs`:**
  - `admin_asigna_y_quita_departamento`: PUT `{"departamento_id": <Ventas>}` → 200 con ese id; PUT `{"departamento_id": null}` → 200 con `null`; PUT `{"nombre":"Luis"}` no toca el departamento.
  - `departamento_inexistente_da_400`: crear y editar con `departamento_id: 9999` → 400 `departamento_inexistente`.
  - `supervisor_que_cambia_de_departamento_deja_el_suyo_sin_supervisor`, `…_que_cambia_de_rol_…`, `…_desactivado_…`: tras cada caso, `departamentos.supervisor_id IS NULL` y hay evento `supervisor_quitado`.
- [x] **Step 2: Correr y ver que fallan** — `cargo test --test usuarios` (en Docker).
- [x] **Step 3: Implementar** los cambios de las Interfaces.
- [x] **Step 4: Correr todo** — `cargo test` y clippy → PASS.
- [x] **Step 5: Commit y push** — `feat(usuarios): asignar departamento y quitar supervisor al moverlo o desactivarlo`.

---

### Task 4: API de feriados, catálogos y recargos ✓

**Files:**
- Create: `api/src/feriados/{mod,modelo,repo,servicio,rutas}.rs`, `api/src/catalogos/{mod,modelo,repo,servicio,rutas,recargos}.rs`, `api/tests/feriados.rs`, `api/tests/catalogos.rs`
- Modify: `api/src/lib.rs`, `api/src/app.rs`

**Interfaces:**
- Consumes: `horas_extra::ConfiguracionRecargos` (ya tiene `Default`, `Serialize`, `Deserialize`), `fechas::hoy_en_panama`.
- Produces:
  - `Feriado { id, fecha: NaiveDate, nombre, activo: bool, precargado: bool }`; entrada `DatosFeriado { fecha: NaiveDate, nombre: String, #[serde(default = "verdadero")] activo: bool }` (POST y PUT de reemplazo completo).
  - `TipoPermiso { id, nombre, con_goce_por_defecto: bool, activo: bool }`; entrada `DatosTipoPermiso { nombre, con_goce_por_defecto, activo (por defecto true) }`.
  - `MotivoIncidencia { id, nombre, activo }`; entrada `DatosMotivo { nombre, activo (por defecto true) }`.
  - `catalogos::recargos::validar_configuracion_recargos(cfg: &ConfiguracionRecargos) -> Result<(), ErrorApi>` (puro): los 8 factores del art. 33 y `factor_exceso_art36` entre 1 y 5; `recargo_descanso_o_domingo` y `recargo_feriado` entre 0 y 5; `tope_diario_horas` mayor que 0 y hasta 24; `tope_semanal_horas` mayor o igual que el diario y hasta 168; máximo 4 decimales. Si no → 400 `recargo_invalido` con el nombre legible del campo en el mensaje (ej.: `"El recargo de feriado debe estar entre 0 y 5."`).
  - `catalogos::repo::leer_recargos(ejecutor) -> Result<ConfiguracionRecargos, ErrorApi>` (sin fila → `Default`) y `guardar_recargos(conexion, &ConfiguracionRecargos)` (upsert en `configuracion`, clave `recargos_horas_extra`). Las rebanadas 5 y 6 leen los recargos con `leer_recargos`.
  - Rutas:
    | Método y ruta | Roles | Notas |
    |---|---|---|
    | `GET /api/feriados?anio=2026` | cualquier sesión | por fecha; sin `anio` = año actual de Panamá; `anio` fuera de 2000–2100 → 400 `anio_invalido`; quien no es rrhh solo ve activos |
    | `POST /api/feriados`, `PUT /api/feriados/{id}` | rrhh | fecha repetida → 409 `feriado_duplicado` ("Ya hay un feriado registrado en esa fecha.") |
    | `GET /api/catalogos/tipos-permiso`, `GET /api/catalogos/motivos` | cualquier sesión | por nombre; quien no es rrhh solo ve activos |
    | `POST`/`PUT /api/catalogos/tipos-permiso[/{id}]`, `POST`/`PUT /api/catalogos/motivos[/{id}]` | rrhh | nombre repetido → 409 `nombre_duplicado` |
    | `GET /api/catalogos/recargos`, `PUT /api/catalogos/recargos` | rrhh | cuerpo y respuesta = `ConfiguracionRecargos` |
  - Auditoría: entidades `feriado`, `tipo_permiso`, `motivo_incidencia`, `configuracion` (id `recargos_horas_extra`), con las acciones de las Global Constraints.

- [x] **Step 1: Prueba unitaria en `recargos.rs`:** `valores_de_fabrica_son_validos` (`Default` pasa); `recargo_feriado_negativo_se_rechaza` (mensaje exacto de arriba); `tope_semanal_menor_que_el_diario_se_rechaza`; `factor_art33_menor_que_1_se_rechaza`.
- [x] **Step 2: Pruebas de integración** en `api/tests/feriados.rs`: `lista_precargados_de_2026` (10 filas, todas `precargado`); `rrhh_agrega_carnaval_y_lo_desactiva` (POST `2026-02-16` "Carnaval" → 201; PUT `activo:false`; el colaborador ya no lo ve en el GET y RRHH sí); `fecha_repetida_al_crear_o_editar_da_409` (crear en `2026-12-25` → 409; editar Carnaval hacia `2026-12-25` → 409); `colaborador_no_puede_crear` (403); `anio_invalido` (`?anio=1800` → 400). En `api/tests/catalogos.rs`: `tipos_precargados_con_goce` (Trámite personal con `con_goce_por_defecto == false`); `rrhh_crea_y_desactiva_tipo_y_motivo`; `nombre_repetido_da_409`; `recargos_por_defecto_y_cambio_auditado` (GET devuelve `recargo_feriado == "1.50"`; PUT con `"2.00"` → 200, un nuevo GET lo devuelve y hay evento `recargos_cambiados`); `recargo_invalido_da_400`; `colaborador_no_ve_recargos` (403).
- [x] **Step 3: Correr y ver que fallan** — `cargo test --lib catalogos`, `--test feriados`, `--test catalogos` (en Docker).
- [x] **Step 4: Implementar** los dos módulos y registrar sus rutas.
- [x] **Step 5: Correr todo** — `cargo test` y clippy → PASS.
- [x] **Step 6: Commit y push** — `feat(organizacion): API de feriados, catálogos y recargos de horas extra`.

---

### Task 5: Web — departamentos, menú de RRHH y departamento en el formulario de usuario ✓

**Files:**
- Create: `app/lib/departamentos/{departamentos_api,lista_departamentos,pantalla_departamentos,formulario_departamento,dialogo_limites,dialogo_horario}.dart`, `app/test/departamentos/pantalla_departamentos_test.dart`
- Modify: `app/lib/usuarios/roles.dart`, `app/lib/navegacion/rutas.dart`, `app/lib/navegacion/barra_superior.dart`, `app/lib/usuarios/usuarios_api.dart`, `app/lib/usuarios/formulario_usuario.dart`, `app/lib/usuarios/lista_usuarios.dart` (si la tabla vive ahí) / `pantalla_usuarios.dart`, `app/test/navegacion/rutas_test.dart`

**Interfaces:**
- Consumes: la API de la Tarea 2 y `departamento_id` de la Tarea 3.
- Produces:
  - `Departamento.fromJson` (`id`, `nombre`, `supervisor` → `SupervisorResumen?`, `limitePorDia`, `limitePorHora`, `horario` → `HorarioBase`, `cantidadPersonas`); `HorarioBase` con `diasLaborables: List<String>`, `horaEntrada`, `horaSalida`, `almuerzoMinutos`, `tipoJornada`, `horasEfectivas: String` y el getter `resumen` → `"Lun–Vie 08:00–17:00 · diurna"` (días consecutivos se escriben como rango; si no, separados por coma: `"Lun, Mié, Vie"`).
  - `DepartamentosApi { listar(), crear(String nombre), editar(int id, String nombre, int? supervisorId), cambiarLimites(int id, int porDia, int porHora), cambiarHorario(int id, {required List<String> dias, required String entrada, required String salida, required int almuerzo}), candidatosSupervisor(int id) }` y `departamentosApiProvider`.
  - `listaDepartamentosProvider` (`AsyncNotifierProvider.autoDispose`, sin reintentos, con `recargar()`), igual que `listaUsuariosProvider`.
  - En `roles.dart`: `const rolesConAccesoAOrganizacion = {'rrhh'};`. En `rutas.dart`: un mapa `rolesPorRuta` (`'/usuarios'`, `'/departamentos'`, `'/feriados'`, `'/catalogos'`) reemplaza el `if` de `/usuarios`; una ruta protegida sin permiso redirige a `/`. En `barra_superior.dart`: para rrhh, entradas `Departamentos`, `Feriados`, `Catálogos` (las dos últimas apuntan a rutas que la Tarea 6 llena; hasta entonces muestran un `Text('Próximamente')`).
  - `UsuarioAdmin.departamentoId: int?`. El formulario de usuario (solo Admin) tiene un desplegable **Departamento** con "Sin departamento" + `listar()`; al editar envía `departamento_id` (número o `null`). La tabla de usuarios muestra la columna **Departamento** (nombre, o "—").
- Pantalla: tabla con columnas *Nombre, Supervisor, Límite por día, Límite por hora, Horario, Personas, Acciones* (botones *Editar*, *Límites*, *Horario*) y botón *Nuevo departamento*. Los diálogos muestran dentro el `mensaje` de la API ante 400/409 (mismo patrón que `FormularioUsuario`). El diálogo de horario usa 7 `FilterChip` (Lun…Dom) y desplegables de horas en pasos de 30 min (`00:00`…`23:30`) y de almuerzo (`0, 30, 60, 90, 120`), así no se pueden elegir horas fuera de bloque.

- [x] **Step 1: Pruebas de widgets** (`MockClient` como en `pantalla_usuarios_test.dart`):
  - `rrhh_ve_departamentos_en_el_menu_y_la_tabla`: con sesión rrhh, el menú tiene *Departamentos* y la tabla muestra `Ventas`, `Lun–Vie 08:00–17:00 · diurna` y `Sin supervisor`.
  - `limite_rechazado_muestra_el_mensaje_de_la_api`: el PUT de límites responde 409 `limite_menor_que_aprobado` y el diálogo sigue abierto mostrando el `mensaje`.
  - `horario_que_excede_el_maximo_muestra_el_mensaje`: 400 `horario_excede_maximo_legal` → se ve el mensaje.
  - `crear_departamento_envia_el_nombre_y_recarga`: el registro de peticiones contiene `POST /api/departamentos` y luego `GET /api/departamentos`.
  - En `rutas_test.dart`: `colaborador_y_admin_no_entran_a_departamentos` (redirige a `/`).
  - En `pantalla_usuarios_test.dart`: `admin_elige_departamento_al_editar` (el PUT lleva `departamento_id`).
  - `resumen_de_horario`: `["lun","mie","vie"]` → `"Lun, Mié, Vie …"`; `["lun".."sab"]` → `"Lun–Sáb …"`.
- [x] **Step 2: Correr y ver que fallan** — `Push-Location app; flutter test; Pop-Location`.
- [x] **Step 3: Implementar** los archivos de las Interfaces.
- [x] **Step 4: Correr** — `flutter test` y `flutter analyze` sin avisos.
- [x] **Step 5: Commit y push** — `feat(app): pantalla de departamentos, menú de RRHH y departamento del usuario`.

---

### Task 6: Web — feriados y catálogos ✓

**Files:**
- Create: `app/lib/feriados/{feriados_api,pantalla_feriados,formulario_feriado}.dart`, `app/lib/catalogos/{catalogos_api,pantalla_catalogos,formulario_catalogo,formulario_recargos}.dart`, `app/test/feriados/pantalla_feriados_test.dart`, `app/test/catalogos/pantalla_catalogos_test.dart`
- Modify: `app/lib/navegacion/rutas.dart` (reemplazar los "Próximamente")

**Interfaces:**
- Consumes: la API de la Tarea 4.
- Produces:
  - `FeriadosApi { listar(int anio), crear(DateTime fecha, String nombre), editar(int id, {required DateTime fecha, required String nombre, required bool activo}) }`; `CatalogosApi { tiposPermiso(), crearTipoPermiso(String nombre, bool conGoce), editarTipoPermiso(int id, …, bool activo), motivos(), crearMotivo(String), editarMotivo(int id, String nombre, bool activo), recargos(), guardarRecargos(Map<String, String>) }` con sus providers.
  - **Feriados:** selector de año (año actual ± 1), tabla *Fecha (DD/MM/AAAA), Nombre, Origen (Precargado / Agregado por RRHH), Estado (Activo / Inactivo)*, acciones *Editar* y *Desactivar/Activar*, botón *Agregar feriado* (fecha con `showDatePicker`).
  - **Catálogos:** `TabBar` con *Tipos de permiso* (columna "Por defecto: Con goce / Sin goce"), *Motivos de ausencia y tardanza* y *Recargos de horas extra*. La pestaña de recargos es un formulario con los 13 campos de `ConfiguracionRecargos`, cada uno con etiqueta en español (ej.: "Jornada diurna · hora extra de día", "Recargo de feriado", "Tope diario (horas)") y un texto de ayuda "1.25 = 25 % sobre la hora normal"; enviados como texto decimal.
- [x] **Step 1: Pruebas de widgets:** `feriados_muestra_precargados_y_agrega_uno` (POST con `fecha == "2026-02-16"`); `fecha_repetida_muestra_el_mensaje` (409 `feriado_duplicado`); `desactivar_feriado_envia_activo_false`; `catalogo_muestra_con_goce_por_defecto`; `recargo_invalido_muestra_el_mensaje` (400 `recargo_invalido`).
- [x] **Step 2: Correr y ver que fallan** — `flutter test`.
- [x] **Step 3: Implementar.**
- [x] **Step 4: Correr** — `flutter test` y `flutter analyze` sin avisos.
- [x] **Step 5: Commit y push** — `feat(app): pantallas de feriados y catálogos`.

---

### Task 7: QA de punta a punta, documentación y cierre ✓

**Files:**
- Create: `QA/pruebas/04-organizacion-rrhh.spec.ts`
- Modify: `QA/ayudas/pantallas.ts` (objetos de página `PantallaDepartamentos`, `PantallaFeriados`, `PantallaCatalogos`), `README.md` (qué hace RRHH en esta rebanada), `docs/superpowers/plans/2026-11-27-rebanada-1-organizacion.md` (marcar ✓)

- [x] **Step 1: Escribir el recorrido** (mismo estilo que `02-recorrido-admin-colaborador.spec.ts`): el Admin crea un usuario RRHH y un supervisor; RRHH entra, crea el departamento *Ventas*, intenta un horario `21:00–06:00` y ve el mensaje del máximo legal, guarda `22:00–06:00` y ve "nocturna", sube los límites a 2/3; el Admin ubica al supervisor en *Ventas*; RRHH lo asigna como supervisor; RRHH ve los feriados precargados de 2026, agrega *Carnaval* 16/02/2026 y lo desactiva; crea el tipo de permiso *Mudanza* sin goce. Al final, la auditoría contiene `departamento_creado`, `horario_cambiado`, `limites_cambiados`, `feriado_creado` y `tipo_permiso_creado` (ayudante `QA/ayudas/auditoria.ts`).
- [x] **Step 2: Correr** — `.\QA\correr.ps1` → todas las pruebas (01–04) en verde.
- [x] **Step 3: Verificación final** — `cargo test`, clippy y `cargo deny check` (en Docker, comandos del README), `flutter test`, `flutter analyze`.
- [x] **Step 4: Commit, push y PR** — `test(qa): recorrido de organización de RRHH de punta a punta`; PR a `main` con "Closes #2" y la nota de que la regla 11 se completa en la rebanada 2; marcar ✓ en este plan y en la issue #2.
