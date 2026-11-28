# Rebanada 2 — Solicitudes y cupos: Plan de implementación

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Colaboradores, supervisores y RRHH piden vacaciones, permisos de día completo y permisos por horas; el supervisor aprueba (primer nivel, marca el goce) y RRHH da la aprobación final; los días y franjas llenos se bloquean en el formulario y en el servidor; al llenarse un cupo, las pendientes que compiten se devuelven en la misma transacción.

**Architecture:** Un módulo nuevo `api/src/solicitudes/` con las capas de siempre (rutas → servicio → repo, DTO aparte). Las reglas puras (máquina de estados, días y franjas que ocupan cupo, permiso por horas dentro del horario, superposición, mensajes, aviso de total) viven en `solicitudes/reglas.rs`, sin SQL ni HTTP. Cada solicitud guarda sus **unidades de cupo** (un día, o una franja de 30 min) en la tabla `cupos_solicitud`, calculadas al enviarla; contar la ocupación es un `COUNT` sobre las unidades de solicitudes **aprobadas**. La aprobación final bloquea primero la fila del departamento (`FOR UPDATE`), lo que pone en fila a las aprobaciones simultáneas del mismo departamento. En Flutter, carpeta `app/lib/solicitudes/` con `solicitudes_api.dart` → notifiers de Riverpod → pantallas.

**Tech Stack:** el mismo de las rebanadas 0 y 1 (Axum 0.8, SQLx 0.8 sin macros `query!`, chrono, MariaDB 11.4, Flutter web con Riverpod 3 y go_router, Playwright en `QA/`). **No se agrega ninguna dependencia.**

**Spec:** [docs/superpowers/specs/2026-11-26-gestio-libre-design.md](../specs/2026-11-26-gestio-libre-design.md) — §5, §6.1, §6.2, §6.3 (reglas 1–12), §6.7, §6.8, §7 (pantallas de solicitud y bandejas), §11. Hoja de ruta: [2026-11-26-hoja-de-ruta.md](2026-11-26-hoja-de-ruta.md). Issue: #3.

## Global Constraints

- Siguen vigentes todas las Global Constraints de la [rebanada 0](2026-11-26-rebanada-0-base.md) y la [rebanada 1](2026-11-27-rebanada-1-organizacion.md): código y mensajes en español, identificadores sin tildes, patrón nombrado en el comentario de cabecera de cada archivo, comentario de una línea en cada función pública, SQL solo con `.bind()`, errores `{"error", "mensaje"}`, CSRF `X-Gestio: 1`, Rust compilado y probado **dentro de Docker** (`docker compose run --rm rust cargo …`), fechas "hoy" con `fechas::hoy_en_panama()`, horas en JSON como `"HH:MM"`.
- **No se modifican** `0001_base.sql` ni `0002_organizacion.sql`; el esquema nuevo va en `api/migrations/0003_solicitudes.sql`.
- **Tipos** (JSON y base): `vacaciones`, `permiso_dia`, `permiso_horas`. **Estados:** `pendiente_supervisor`, `pendiente_rrhh`, `aprobada`, `rechazada`, `devuelta`, `cancelada`.
- **Quién pide:** `colaborador`, `supervisor`, `rrhh` (gerencia y admin → 403). Sin departamento → 409 `sin_departamento` ("Primero RRHH debe asignarte a un departamento.").
- **Estado inicial** (§6.2): `rrhh` → `aprobada` (autoaprobación con las mismas reglas de cupo y devolución); `supervisor`, o departamento sin supervisor → `pendiente_rrhh`; los demás → `pendiente_supervisor`.
- **Fechas:** `fecha_inicio >= hoy` (si no → 400 `fecha_pasada`); `fecha_inicio <= fecha_fin` y rango de máximo **366** días (si no → 400 `rango_invalido`). En `permiso_horas`, `fecha_fin` = `fecha_inicio` (si llega otra → 400 `rango_invalido`).
- **Textos libres** (`comentario` opcional del solicitante, `motivo` de rechazo obligatorio): `trim`, máximo **300** caracteres, guardados y mostrados como dato.
- **Autorización:** el supervisor solo actúa sobre solicitudes de un departamento cuyo `departamentos.supervisor_id` es él; una solicitud que no puede ver → **404** (no se revela que existe). El solicitante solo ve y cancela/reenvía las suyas.
- **Orden de bloqueo** (evita deadlocks): **usuario → departamento → solicitudes**. Toda transacción que cambia estados de solicitudes de un departamento bloquea antes la fila de ese departamento.
- **Auditoría** (entidad `solicitud`, en la misma transacción): `solicitud_creada`, `solicitud_reenviada`, `solicitud_aprobada_supervisor`, `solicitud_aprobada` (final; en la autoaprobación `valor_nuevo` lleva `"autoaprobada": true`), `solicitud_rechazada`, `solicitud_devuelta`, `solicitud_cancelada`.
- **Rama local** `rebanada-2-solicitudes`; un commit por tarea. **Por pedido de Gabriel (2026-11-28) en esta rebanada NO se hace `git push` ni PR** hasta que él lo diga; se hace la rebanada completa sin parar entre tareas.
- Fechas de prueba en Rust: semana del **lunes 2027-03-01 al domingo 2027-03-07** (sin feriados), para que sigan en el futuro durante la entrega.

## Review Focus

1. **Dos personas en el último cupo con aprobaciones simultáneas de RRHH:** exactamente una queda `aprobada`, la otra termina `devuelta` (o la segunda petición recibe 409), y nunca hay más aprobadas que el límite. → Prueba de carrera en Tarea 3.
2. **La misma persona pide dos veces días que se cruzan** (vacaciones 01–05/03 y permiso de día el 03/03, o dos permisos por horas 09:00–10:00 y 09:30–11:00): 409 `solicitud_superpuesta`, nunca dos solicitudes activas sobre el mismo día. Dos permisos por horas sin cruce el mismo día sí se permiten. → Pruebas en Tareas 1 y 2.
3. **Departamento con horario que cruza medianoche** (`22:00–06:00`): un permiso por horas `23:00–01:00` del día laborable es válido y ocupa 4 franjas (23:00, 23:30, 00:00, 00:30); `21:00–23:00` y `05:00–07:00` se rechazan por salir del horario. → Prueba en Tarea 1.
4. **Solicitudes que quedaron en "Pendiente supervisor" y el departamento se queda sin supervisor** (lo movieron o desactivaron): no quedan huérfanas; aparecen en la bandeja de RRHH, que las puede aprobar (pasan directo a `aprobada`) o rechazar. → Prueba en Tarea 3.
5. **Permiso de día en un rango que solo tiene sábado, domingo o feriados** (`2027-03-06`–`2027-03-07`): 400 `sin_dias_laborables`; unas vacaciones en ese mismo rango sí se aceptan (descuentan saldo en la rebanada 3) pero no ocupan cupo. → Prueba en Tarea 2.

## Decisiones de este plan (para que Gabriel las revise)

- **Unidades de cupo guardadas:** al enviar (o reenviar) una solicitud se guardan sus unidades en `cupos_solicitud`: un día laborable no feriado por fila (`franja_inicio NULL`) para vacaciones y permiso de día; una franja de 30 min por fila para el permiso por horas. Se usa el horario vigente en **cada fecha** y los feriados **activos**. Si después cambia el horario o se agrega un feriado, las unidades ya guardadas no se tocan (§6.7: "los registros ya aprobados no se tocan").
- **Mensaje de franja llena** (el spec solo fija el del día): *"La franja de las HH:MM del DD/MM/AAAA ya no está disponible en tu departamento. Ajusta las horas y vuelve a enviarla."*
- **Al pedir** un día o franja ya llenos el servidor responde 409 `dia_no_disponible` con el mismo texto (cambiando "vuelve a enviarla" por "vuelve a intentarlo"), y al aprobar en RRHH 409 `cupo_lleno` con *"No se puede aprobar: el día DD/MM/AAAA ya alcanzó el límite del departamento."* (o "la franja de las HH:MM del DD/MM/AAAA").
- **Superposición:** una persona no puede tener dos solicitudes activas (`pendiente_*` o `aprobada`) que compartan un día; la única excepción son dos permisos por horas del mismo día cuyas franjas no se cruzan.
- **"Menos de una jornada":** un permiso por horas no puede cubrir de la entrada a la salida completa (para eso está el permiso de día).
- **Solicitudes huérfanas** (Review Focus 4): RRHH ve y decide las `pendiente_supervisor` de departamentos **sin supervisor**.
- **Reenviar una devuelta** (`PUT /api/solicitudes/{id}`) toma el departamento **actual** del solicitante (es un envío nuevo; regla 12 se cumple porque cada envío guarda su departamento) y actualiza `enviada_en` (orden de llegada).
- **Cancelar una aprobada** solo si `hoy < fecha_inicio`; la puede cancelar el solicitante o RRHH.
- **Saldo de vacaciones y su advertencia** quedan para la rebanada 3; esta rebanada no valida saldo.
- **Regla 11** (no bajar un límite por debajo de lo aprobado): se completa `departamentos::repo::ocupacion_aprobada_futura` con la tabla nueva (Tarea 4).

---

## Estructura de archivos

```
api/migrations/0003_solicitudes.sql        solicitudes, cupos_solicitud
api/src/solicitudes/mod.rs
api/src/solicitudes/reglas.rs              PURO: estados, transiciones, unidades de cupo, franjas, superposición, mensajes, aviso de total
api/src/solicitudes/modelo.rs              fila, DTO de entrada y salida
api/src/solicitudes/repo.rs                SQL de solicitudes, unidades y ocupación
api/src/solicitudes/servicio.rs            crear, reenviar, cancelar, listar, disponibilidad
api/src/solicitudes/aprobaciones.rs        bandejas, aprobar/rechazar, devolución automática (servicio)
api/src/solicitudes/rutas.rs               /api/solicitudes/*
api/src/feriados/repo.rs                   (modificar) feriados_activos_entre
api/src/departamentos/repo.rs              (modificar) horarios_del_departamento, ocupacion_aprobada_futura real
api/src/usuarios/servicio.rs               (modificar) al cambiar de departamento devuelve las pendientes
api/src/{lib,app}.rs                       (modificar) registrar módulo y rutas
api/tests/solicitudes.rs, api/tests/aprobaciones.rs, api/tests/departamentos.rs y usuarios.rs (agregar casos)
app/lib/solicitudes/{solicitudes_api,mis_solicitudes,pantalla_mis_solicitudes,formulario_solicitud,
                     bandeja,pantalla_aprobaciones,dialogo_aprobar,dialogo_rechazar}.dart
app/lib/usuarios/roles.dart, app/lib/navegacion/{rutas,barra_superior}.dart   (modificar)
app/test/solicitudes/{formulario_solicitud_test,pantalla_mis_solicitudes_test,pantalla_aprobaciones_test}.dart
QA/pruebas/05-solicitudes-y-cupos.spec.ts, QA/ayudas/{pantallas,entorno,fechas}.ts
```

---

### Task 1: Esquema de solicitudes y reglas puras ✓

**Files:**
- Create: `api/migrations/0003_solicitudes.sql`, `api/src/solicitudes/mod.rs`, `api/src/solicitudes/reglas.rs`
- Modify: `api/src/lib.rs` (`pub mod solicitudes;`)

**Interfaces:**
- Produces (tablas, `InnoDB`, `utf8mb4_unicode_ci`, fechas `DATETIME(3)` UTC):
  - `solicitudes(id BIGINT UNSIGNED PK AUTO_INCREMENT, solicitante_id FK→usuarios NOT NULL, departamento_id FK→departamentos NOT NULL, tipo ENUM('vacaciones','permiso_dia','permiso_horas') NOT NULL, tipo_permiso_id FK→tipos_permiso NULL, fecha_inicio DATE NOT NULL, fecha_fin DATE NOT NULL, hora_inicio TIME NULL, hora_fin TIME NULL, comentario VARCHAR(300) NULL, estado ENUM(<los 6>) NOT NULL, con_goce BOOL NULL, motivo_rechazo VARCHAR(300) NULL, mensaje_devolucion VARCHAR(300) NULL, decidida_supervisor_por FK→usuarios NULL, decidida_rrhh_por FK→usuarios NULL, enviada_en DATETIME(3) NOT NULL, creado_en, actualizado_en, INDEX(departamento_id, estado), INDEX(solicitante_id, estado, fecha_inicio))`
  - `cupos_solicitud(id BIGINT UNSIGNED PK AUTO_INCREMENT, solicitud_id FK→solicitudes ON DELETE CASCADE NOT NULL, fecha DATE NOT NULL, franja_inicio TIME NULL /* NULL = día completo */, INDEX(fecha, franja_inicio), INDEX(solicitud_id))`
- En `solicitudes::reglas` (todo `pub`):
  - `enum TipoSolicitud { Vacaciones, PermisoDia, PermisoHoras }` con `codigo()` y `desde_codigo(&str) -> Result<Self, ErrorApi>` (desconocido → 400 `tipo_invalido`); `es_por_dia(self) -> bool`.
  - `enum EstadoSolicitud { PendienteSupervisor, PendienteRrhh, Aprobada, Rechazada, Devuelta, Cancelada }` con `codigo()`, `desde_codigo` y `es_activa(self)` (pendientes o aprobada). Ambos enums con `Serialize` en `snake_case` y `TryFrom<String>` (como `Rol`).
  - `enum AccionSolicitud { AprobarSupervisor, AprobarRrhh { departamento_sin_supervisor: bool }, Rechazar { por_rrhh: bool, departamento_sin_supervisor: bool }, Devolver, Cancelar, Reenviar }`.
  - `siguiente_estado(actual: EstadoSolicitud, accion: AccionSolicitud) -> Result<EstadoSolicitud, ErrorApi>` — la máquina de estados de §6.2: `PendienteSupervisor+AprobarSupervisor → PendienteRrhh`; `PendienteRrhh+AprobarRrhh → Aprobada`; `PendienteSupervisor+AprobarRrhh{sin_supervisor:true} → Aprobada`; `Rechazar` desde `PendienteSupervisor` (supervisor, o RRHH si sin supervisor) o `PendienteRrhh` (solo RRHH) → `Rechazada`; `Devolver` desde pendientes → `Devuelta`; `Cancelar` desde pendientes, `Devuelta` o `Aprobada` → `Cancelada`; `Reenviar` desde `Devuelta` → `PendienteSupervisor` (el servicio lo reemplaza por el estado inicial que corresponda). Todo lo demás → 409 `transicion_invalida` con mensaje `"La solicitud está <estado legible> y no admite esta acción."` (estados legibles: "pendiente del supervisor", "pendiente de RRHH", "aprobada", "rechazada", "devuelta", "cancelada").
  - `estado_inicial(rol: Rol, departamento_tiene_supervisor: bool) -> EstadoSolicitud`.
  - `puede_cancelar_aprobada(fecha_inicio: NaiveDate, hoy: NaiveDate) -> bool` (`hoy < fecha_inicio`).
  - `struct HorarioVigencia { vigente_desde: NaiveDate, dias_laborables: Vec<Weekday>, entrada: NaiveTime, salida: NaiveTime }` y `horario_en(horarios: &[HorarioVigencia], fecha) -> Option<&HorarioVigencia>` (el de `vigente_desde` mayor que no pase de `fecha`).
  - `es_dia_de_cupo(horarios, feriados: &HashSet<NaiveDate>, fecha) -> bool` (laborable según su horario y no feriado).
  - `dias_de_cupo(desde, hasta, horarios, feriados) -> Vec<NaiveDate>`.
  - `franjas_de_permiso(inicio: NaiveTime, fin: NaiveTime, horario: &HorarioVigencia) -> Result<Vec<NaiveTime>, ErrorApi>`: minutos `:00`/`:30` (si no → 400 `horas_fuera_de_bloques`); se mide todo como minutos desde la entrada, módulo 24 h, para soportar horarios que cruzan medianoche; debe cumplirse `0 <= desde(inicio) < desde(fin) <= duración_jornada` (si no → 400 `fuera_de_horario`, "El permiso debe quedar dentro de tu horario (HH:MM a HH:MM)."); mínimo 30 min (implícito por bloques); si cubre la jornada completa → 400 `permiso_de_jornada_completa` ("Para ausentarte toda la jornada pide un permiso de día completo."). Devuelve el inicio de cada franja de 30 min.
  - `#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)] struct UnidadCupo { fecha: NaiveDate, franja: Option<NaiveTime> }`.
  - `struct SolicitudActiva { tipo: TipoSolicitud, fecha_inicio, fecha_fin, franjas: Vec<NaiveTime> }` y `se_superpone(nueva: &SolicitudActiva, existentes: &[SolicitudActiva]) -> bool` (regla de "Decisiones").
  - `primera_unidad_llena(unidades: &[UnidadCupo], ocupacion: &HashMap<UnidadCupo, u32>, limite: u32) -> Option<UnidadCupo>` (en orden de fecha y franja; llena = `ocupación >= límite`).
  - Mensajes: `mensaje_devolucion(u: UnidadCupo) -> String`, `mensaje_no_disponible_al_pedir(u) -> String`, `mensaje_cupo_lleno_al_aprobar(u) -> String` (textos exactos en "Decisiones"; fechas `DD/MM/AAAA`). `MENSAJE_CAMBIO_DE_DEPARTAMENTO: &str = "Cambiaste de departamento; vuelve a enviarla."`.
  - `struct AvisoTotal { fecha: NaiveDate, franja: Option<NaiveTime>, personas: u32 }` (Serialize; franja como `"HH:MM"`) y `aviso_total(unidades: &[UnidadCupo], fuera_por_dia: &HashMap<NaiveDate, u32>, fuera_por_franja: &HashMap<(NaiveDate, NaiveTime), u32>) -> Option<AvisoTotal>`: para cada unidad, personas = aprobadas de día ese día + aprobadas por horas (en un día: las de cualquier franja del día; en una franja: las de esa franja) + 1 (la solicitud misma). Devuelve el máximo (empate: la primera fecha/franja).

- [x] **Step 1: Pruebas unitarias en `reglas.rs`** (`#[cfg(test)] mod pruebas`, ayudantes `f("2027-03-01")`, `h("08:00")`, `lun_vie()`):

```rust
#[test] fn flujo_normal_y_transiciones_invalidas() {
    use EstadoSolicitud::*; use AccionSolicitud::*;
    assert_eq!(siguiente_estado(PendienteSupervisor, AprobarSupervisor).unwrap(), PendienteRrhh);
    assert_eq!(siguiente_estado(PendienteRrhh, AprobarRrhh { departamento_sin_supervisor: false }).unwrap(), Aprobada);
    assert_eq!(siguiente_estado(PendienteSupervisor, AprobarRrhh { departamento_sin_supervisor: true }).unwrap(), Aprobada);
    assert!(siguiente_estado(PendienteSupervisor, AprobarRrhh { departamento_sin_supervisor: false }).is_err());
    assert_eq!(siguiente_estado(Aprobada, Cancelar).unwrap(), Cancelada);
    assert_eq!(siguiente_estado(Devuelta, Reenviar).unwrap(), PendienteSupervisor);
    let Err(ErrorApi::Conflicto { codigo, mensaje }) = siguiente_estado(Rechazada, Cancelar) else { panic!() };
    assert_eq!(codigo, "transicion_invalida");
    assert_eq!(mensaje, "La solicitud está rechazada y no admite esta acción.");
    assert!(siguiente_estado(Devuelta, Devolver).is_err());
    assert!(siguiente_estado(PendienteRrhh, Rechazar { por_rrhh: false, departamento_sin_supervisor: false }).is_err());
}
#[test] fn estado_inicial_segun_rol() {
    assert_eq!(estado_inicial(Rol::Colaborador, true), EstadoSolicitud::PendienteSupervisor);
    assert_eq!(estado_inicial(Rol::Colaborador, false), EstadoSolicitud::PendienteRrhh);
    assert_eq!(estado_inicial(Rol::Supervisor, true), EstadoSolicitud::PendienteRrhh);
    assert_eq!(estado_inicial(Rol::Rrhh, true), EstadoSolicitud::Aprobada);
}
#[test] fn dias_de_cupo_saltan_fin_de_semana_y_feriados() {
    let horarios = [vigencia("2026-01-01", lun_vie(), "08:00", "17:00")];
    let feriados = HashSet::from([f("2027-03-03")]);
    assert_eq!(dias_de_cupo(f("2027-03-01"), f("2027-03-07"), &horarios, &feriados),
               vec![f("2027-03-01"), f("2027-03-02"), f("2027-03-04"), f("2027-03-05")]);
}
#[test] fn el_horario_de_cada_fecha_es_el_vigente_en_esa_fecha() {
    let horarios = [vigencia("2026-01-01", lun_vie(), "08:00", "17:00"), vigencia("2027-03-04", lun_a_sab(), "08:00", "16:00")];
    assert!(!es_dia_de_cupo(&horarios, &HashSet::new(), f("2027-02-27"))); // sábado con el horario viejo
    assert!(es_dia_de_cupo(&horarios, &HashSet::new(), f("2027-03-06")));  // sábado con el nuevo
}
#[test] fn franjas_dentro_del_horario() {
    let diurno = vigencia("2026-01-01", lun_vie(), "08:00", "17:00");
    assert_eq!(franjas_de_permiso(h("09:00"), h("10:30"), &diurno).unwrap(), vec![h("09:00"), h("09:30"), h("10:00")]);
    assert!(matches!(franjas_de_permiso(h("07:30"), h("09:00"), &diurno), Err(ErrorApi::Validacion { codigo: "fuera_de_horario", .. })));
    assert!(matches!(franjas_de_permiso(h("09:15"), h("10:00"), &diurno), Err(ErrorApi::Validacion { codigo: "horas_fuera_de_bloques", .. })));
    assert!(matches!(franjas_de_permiso(h("10:00"), h("10:00"), &diurno), Err(ErrorApi::Validacion { codigo: "fuera_de_horario", .. })));
    assert!(matches!(franjas_de_permiso(h("08:00"), h("17:00"), &diurno), Err(ErrorApi::Validacion { codigo: "permiso_de_jornada_completa", .. })));
}
#[test] fn franjas_en_horario_que_cruza_medianoche() {
    let nocturno = vigencia("2026-01-01", lun_vie(), "22:00", "06:00");
    assert_eq!(franjas_de_permiso(h("23:00"), h("01:00"), &nocturno).unwrap(), vec![h("23:00"), h("23:30"), h("00:00"), h("00:30")]);
    assert!(franjas_de_permiso(h("21:00"), h("23:00"), &nocturno).is_err());
    assert!(franjas_de_permiso(h("05:00"), h("07:00"), &nocturno).is_err());
}
#[test] fn superposicion_de_solicitudes() {
    let vac = activa(TipoSolicitud::Vacaciones, "2027-03-01", "2027-03-05", &[]);
    assert!(se_superpone(&activa(TipoSolicitud::PermisoDia, "2027-03-03", "2027-03-03", &[]), &[vac]));
    let p1 = activa(TipoSolicitud::PermisoHoras, "2027-03-02", "2027-03-02", &["09:00", "09:30"]);
    assert!(se_superpone(&activa(TipoSolicitud::PermisoHoras, "2027-03-02", "2027-03-02", &["09:30", "10:00"]), &[p1.clone()]));
    assert!(!se_superpone(&activa(TipoSolicitud::PermisoHoras, "2027-03-02", "2027-03-02", &["14:00"]), &[p1]));
}
#[test] fn mensajes_con_fecha_y_franja() {
    let dia = UnidadCupo { fecha: f("2027-03-03"), franja: None };
    assert_eq!(mensaje_devolucion(dia), "El día 03/03/2027 ya no está disponible en tu departamento. Ajusta las fechas y vuelve a enviarla.");
    let franja = UnidadCupo { fecha: f("2027-03-03"), franja: Some(h("10:00")) };
    assert_eq!(mensaje_devolucion(franja), "La franja de las 10:00 del 03/03/2027 ya no está disponible en tu departamento. Ajusta las horas y vuelve a enviarla.");
    assert_eq!(mensaje_cupo_lleno_al_aprobar(dia), "No se puede aprobar: el día 03/03/2027 ya alcanzó el límite del departamento.");
}
#[test] fn primera_unidad_llena_y_aviso_total() {
    let (d1, d2) = (UnidadCupo { fecha: f("2027-03-01"), franja: None }, UnidadCupo { fecha: f("2027-03-02"), franja: None });
    let ocupacion = HashMap::from([(d2, 1)]);
    assert_eq!(primera_unidad_llena(&[d1, d2], &ocupacion, 1), Some(d2));
    assert_eq!(primera_unidad_llena(&[d1, d2], &ocupacion, 2), None);
    let aviso = aviso_total(&[d1, d2], &HashMap::from([(f("2027-03-02"), 1)]), &HashMap::from([((f("2027-03-02"), h("09:00")), 2)])).unwrap();
    assert_eq!((aviso.fecha, aviso.franja, aviso.personas), (f("2027-03-02"), None, 4));
}
#[test] fn cancelar_aprobada_solo_antes_del_inicio() {
    assert!(puede_cancelar_aprobada(f("2027-03-02"), f("2027-03-01")));
    assert!(!puede_cancelar_aprobada(f("2027-03-01"), f("2027-03-01")));
}
```

- [x] **Step 2: Correr y ver que fallan** — `docker compose run --rm rust cargo test --lib solicitudes::reglas` → no compila.
- [x] **Step 3: Implementar** `0003_solicitudes.sql`, `mod.rs` (por ahora solo `pub mod reglas;`) y `reglas.rs`. Para leer el texto `ENUM` de la base, `TryFrom<String>` como en `roles.rs`.
- [x] **Step 4: Correr todo** — `docker compose run --rm rust cargo test` (todas, incluidas las migraciones que aplica `#[sqlx::test]`) y clippy `-D warnings` → PASS.
- [x] **Step 5: Commit** — `feat(solicitudes): esquema y reglas puras de estados, cupos y franjas`.

---

### Task 2: API para pedir, ver, reenviar y cancelar solicitudes ✓

**Files:**
- Create: `api/src/solicitudes/{modelo,repo,servicio,rutas,aprobaciones}.rs`, `api/tests/solicitudes.rs`
- Modify: `api/src/solicitudes/mod.rs`, `api/src/app.rs`, `api/src/feriados/repo.rs`, `api/src/departamentos/repo.rs`

**Interfaces:**
- Consumes: todo `solicitudes::reglas` (Tarea 1); `departamentos::repo::{buscar_por_id, buscar_por_id_para_actualizar}`, `departamentos::reglas::{dias_desde_texto, hora_desde_texto, hora_a_texto}`, `catalogos::repo::buscar_tipo`, `usuarios::repo::buscar_por_id_para_actualizar`, `auditoria::registrar`, `validacion::validar_texto`.
- Produces:
  - `feriados::repo::feriados_activos_entre(ejecutor, desde, hasta) -> Result<HashSet<NaiveDate>, ErrorApi>`.
  - `departamentos::repo::horarios_del_departamento(ejecutor, departamento_id) -> Result<Vec<HorarioBaseFila>, ErrorApi>` (por `vigente_desde`) y en `solicitudes::servicio` la conversión `a_vigencias(&[HorarioBaseFila]) -> Vec<HorarioVigencia>`.
  - Modelo: `SolicitudFila` (`FromRow`, `tipo` y `estado` con `#[sqlx(try_from = "String")]`); entrada `NuevaSolicitud { tipo: String, tipo_permiso_id: Option<u64>, fecha_inicio: NaiveDate, fecha_fin: Option<NaiveDate>, hora_inicio: Option<String>, hora_fin: Option<String>, comentario: Option<String> }` (POST y PUT de reenvío usan la misma); salida `SolicitudPublica { id, solicitante: PersonaResumen { id, nombre_completo }, departamento: { id, nombre }, tipo, tipo_permiso: Option<{ id, nombre }>, fecha_inicio, fecha_fin, hora_inicio: Option<String>, hora_fin: Option<String>, comentario, estado, con_goce: Option<bool>, motivo_rechazo, mensaje_devolucion, dias_de_cupo: u32 /* unidades de día; en permiso por horas, 0 */, horas: Option<Decimal> /* solo permiso por horas */, enviada_en: NaiveDateTime }`.
  - `Disponibilidad { departamento_id, limite_por_dia, limite_por_hora, dias: Vec<DiaDisponible { fecha, laborable: bool, feriado: bool, lleno: bool, hora_entrada: Option<String>, hora_salida: Option<String> }>, franjas_llenas: Vec<{ fecha, inicio: String }> }`.
  - Repo (`solicitudes::repo`): `insertar`, `reemplazar_para_reenvio`, `guardar_unidades(conexion, solicitud_id, &[UnidadCupo])` (borra las anteriores e inserta), `buscar_por_id`, `buscar_por_id_para_actualizar`, `listar_de_solicitante`, `cambiar_estado(conexion, id, estado, campos…)`, `activas_de_persona_entre(conexion, solicitante_id, desde, hasta, excluir: Option<u64>) -> Vec<SolicitudActiva>`, `ocupacion_por_dia(ejecutor, departamento_id, desde, hasta) -> HashMap<NaiveDate, u32>` y `ocupacion_por_franja(…) -> HashMap<(NaiveDate, NaiveTime), u32>` (personas distintas con solicitudes **aprobadas** del departamento), `unidades_de(ejecutor, solicitud_id) -> Vec<UnidadCupo>`.
  - Servicio: `crear(estado, actor: &Usuario, ip, nueva) -> SolicitudPublica`, `reenviar(estado, actor, ip, id, nueva)`, `cancelar(estado, actor, ip, id)`, `mias(estado, actor) -> Vec<SolicitudPublica>` (más recientes primero), `disponibilidad(estado, actor, desde, hasta) -> Disponibilidad`. **La autoaprobación de RRHH** llama a `aprobaciones::aprobar_en_transaccion` de la Tarea 3; en esta tarea se deja la función `aprobar_en_transaccion` declarada en `aprobaciones.rs` con la parte de cupo (verificar con `primera_unidad_llena` → 409 `cupo_lleno`, pasar a `aprobada`) y la Tarea 3 le agrega la devolución.
  - Rutas:
    | Método y ruta | Roles | Respuesta |
    |---|---|---|
    | `POST /api/solicitudes` | colaborador, supervisor, rrhh | 201 `SolicitudPublica` |
    | `GET /api/solicitudes/mias` | colaborador, supervisor, rrhh | `Vec<SolicitudPublica>` |
    | `GET /api/solicitudes/disponibilidad?desde=&hasta=` | colaborador, supervisor, rrhh | `Disponibilidad` del departamento del actor (rango ≤ 366 días, si no 400 `rango_invalido`) |
    | `PUT /api/solicitudes/{id}` | el solicitante, solo si `devuelta` | `SolicitudPublica` (reenvío) |
    | `POST /api/solicitudes/{id}/cancelar` | el solicitante; RRHH solo si `aprobada` | `SolicitudPublica` |
- Orden de validación en `crear`/`reenviar`: rol → departamento del actor → tipo → `tipo_permiso_id` activo para permisos (si falta o está inactivo → 400 `tipo_permiso_invalido`; en vacaciones se ignora) → fechas (`fecha_pasada`, `rango_invalido`) → unidades: día → `dias_de_cupo` (permiso de día sin días → 400 `sin_dias_laborables`, "El rango elegido no tiene días laborables."); horas → la fecha debe ser día de cupo (si no → 400 `dia_no_laborable`, "Ese día no es laborable en tu departamento o es feriado.") y `franjas_de_permiso`; `horas_obligatorias` si faltan las horas → superposición (409 `solicitud_superpuesta`, "Ya tienes otra solicitud en esas fechas.") → transacción: bloquear usuario y luego departamento (`FOR UPDATE`), `primera_unidad_llena` contra el límite que corresponda (409 `dia_no_disponible`) → insertar, guardar unidades, auditar `solicitud_creada`/`solicitud_reenviada` → si el estado inicial es `aprobada` (RRHH), `aprobar_en_transaccion` → commit.
- `con_goce` inicial: `tipos_permiso.con_goce_por_defecto` para permisos; `NULL` en vacaciones.

- [x] **Step 1: Pruebas de integración en `api/tests/solicitudes.rs`** (ayudantes locales: `persona_con_sesion(pool, app, correo, rol, departamento_id) -> (id, cookie)`, `departamento(pool, nombre, supervisor: Option<u64>, limite_dia, limite_hora) -> u64` vía SQL directo con horario lun–vie 08:00–17:00 vigente desde `2026-01-01`, `tipo_permiso(pool, "Cita médica")`, `pedir_vacaciones(app, cookie, "2027-03-01", "2027-03-05")`):
  - `colaborador_pide_vacaciones_y_queda_pendiente_del_supervisor`: 201, `estado == "pendiente_supervisor"`, `dias_de_cupo == 5`, `con_goce == null`; en `cupos_solicitud` hay 5 filas; evento `solicitud_creada`.
  - `sin_supervisor_o_siendo_supervisor_va_directo_a_rrhh` y `rrhh_se_autoaprueba` (`estado == "aprobada"`, evento `solicitud_aprobada` con `valor_nuevo.autoaprobada == true`).
  - `permiso_de_dia_toma_el_goce_del_tipo`: `Trámite personal` → `con_goce == false`.
  - `permiso_de_dia_en_fin_de_semana_se_rechaza_y_vacaciones_no` (Review Focus 5): permiso `2027-03-06`–`07` → 400 `sin_dias_laborables`; vacaciones mismo rango → 201 con `dias_de_cupo == 0`.
  - `permiso_por_horas_valida_horario_y_bloques`: `09:00–10:30` → 201, `horas == "1.5"`, 3 filas con franja; `07:30–09:00` → 400 `fuera_de_horario`; sábado → 400 `dia_no_laborable`; sin horas → 400 `horas_obligatorias`.
  - `fechas_pasadas_y_rangos_invalidos`: inicio `2026-01-05` → 400 `fecha_pasada`; fin antes de inicio → 400 `rango_invalido`; tipo `"licencia"` → 400 `tipo_invalido`.
  - `misma_persona_no_puede_superponer` (Review Focus 2): vacaciones 01–05/03 y luego permiso de día 03/03 → 409 `solicitud_superpuesta`; dos permisos por horas 09:00–10:00 y 14:00–15:00 del 02/03 → ambos 201.
  - `dia_lleno_se_rechaza_al_pedir`: límite por día 1, RRHH del departamento autoaprueba el 03/03; un colaborador pide 01–05/03 → 409 `dia_no_disponible` con mensaje que contiene `03/03/2027`; un permiso por horas el 03/03 **sí** se acepta (contadores independientes, regla 10).
  - `disponibilidad_marca_llenos_feriados_y_no_laborables`: con el 03/03 lleno y un feriado activo el 04/03, `GET …disponibilidad?desde=2027-03-01&hasta=2027-03-07` → 7 días; `03` `lleno: true`; `04` `feriado: true`; `06` `laborable: false`; `01` `hora_entrada == "08:00"`.
  - `cancelar_pendiente_y_aprobada`: cancelar una pendiente → `cancelada`; RRHH autoaprobada con inicio futuro → cancelar → `cancelada` y la ocupación del día vuelve a 0 (un colaborador ya puede pedir ese día); otra persona → 404; cancelar dos veces → 409 `transicion_invalida`.
  - `reenviar_solo_devueltas`: `PUT` sobre una pendiente → 409 `transicion_invalida`; sobre una `devuelta` (puesta con SQL) con fechas nuevas → 200, `estado == "pendiente_supervisor"`, `mensaje_devolucion == null`, unidades recalculadas; evento `solicitud_reenviada`.
  - `gerencia_y_admin_no_piden` (403) y `sin_departamento_da_409`.
- [x] **Step 2: Correr y ver que fallan** — `docker compose run --rm rust cargo test --test solicitudes`.
- [x] **Step 3: Implementar** modelo, repo, servicio, rutas, el esqueleto de `aprobaciones.rs` descrito arriba y registrar las rutas.
- [x] **Step 4: Correr todo** — `cargo test` y clippy → PASS.
- [x] **Step 5: Commit** — `feat(solicitudes): pedir, reenviar y cancelar con bloqueo de días y franjas llenos`.

---

### Task 3: Aprobaciones en dos niveles, devolución automática y carrera ✓

**Files:**
- Modify: `api/src/solicitudes/aprobaciones.rs`, `api/src/solicitudes/rutas.rs`, `api/src/solicitudes/repo.rs`, `api/src/solicitudes/modelo.rs`
- Create: `api/tests/aprobaciones.rs`

**Interfaces:**
- Consumes: Tareas 1 y 2.
- Produces:
  - Entradas: `Aprobacion { con_goce: Option<bool> }` (solo cuenta en permisos; ausente = se conserva), `Rechazo { motivo: String }` (vacío o > 300 → 400 `motivo_obligatorio`, "Escribe el motivo del rechazo (máximo 300 caracteres).").
  - Salida de la bandeja de RRHH: `SolicitudEnBandeja { #[serde(flatten)] solicitud: SolicitudPublica, orden_de_llegada: u32 /* 1, 2, 3… por enviada_en */, aviso_total: Option<AvisoTotal> }`.
  - `aprobaciones::aprobar_en_transaccion(conexion, actor_id, ip, solicitud: &SolicitudFila, departamento: &Departamento, autoaprobada: bool) -> Result<(), ErrorApi>`: el departamento ya está bloqueado por quien llama; verifica cupo de sus unidades (409 `cupo_lleno` con `mensaje_cupo_lleno_al_aprobar`), pasa a `aprobada`, audita `solicitud_aprobada`, y luego para cada unidad que con esta aprobación llegó al límite busca las solicitudes **pendientes** (`pendiente_supervisor` o `pendiente_rrhh`) del mismo departamento con esa unidad (la misma fecha y, para franjas, la misma franja; día y franja no se cruzan, regla 10), las bloquea `FOR UPDATE`, las pasa a `devuelta` con `mensaje_devolucion(unidad)` (la primera unidad llena que contienen) y audita `solicitud_devuelta` por cada una.
  - `repo::pendientes_con_unidad(conexion, departamento_id, unidad, excluir_id) -> Vec<u64>` (con `FOR UPDATE`).
  - Rutas:
    | Método y ruta | Roles | Notas |
    |---|---|---|
    | `GET /api/solicitudes/bandeja-supervisor` | supervisor | `pendiente_supervisor` del departamento que lidera, por `enviada_en` ascendente; si no lidera ninguno, lista vacía |
    | `POST /api/solicitudes/{id}/aprobar-supervisor` | supervisor | debe liderar el departamento de la solicitud (si no → 404); no puede aprobar la suya (404); guarda `con_goce` y `decidida_supervisor_por`; audita `solicitud_aprobada_supervisor` |
    | `GET /api/solicitudes/bandeja-rrhh` | rrhh | `pendiente_rrhh` + `pendiente_supervisor` de departamentos sin supervisor, por `enviada_en` ascendente, con `orden_de_llegada` y `aviso_total` |
    | `POST /api/solicitudes/{id}/aprobar-rrhh` | rrhh | transacción: leer la solicitud, bloquear su departamento, releerla `FOR UPDATE`, `siguiente_estado(AprobarRrhh{…})`, `con_goce`, `decidida_rrhh_por`, `aprobar_en_transaccion` |
    | `POST /api/solicitudes/{id}/rechazar` | supervisor (de ese departamento, en `pendiente_supervisor`) o rrhh | `motivo_rechazo`, `decidida_*_por`; audita `solicitud_rechazada` |
  - La autoaprobación de RRHH (Tarea 2) pasa a devolver también a las pendientes que compiten (mismo camino de código).

- [x] **Step 1: Pruebas de integración en `api/tests/aprobaciones.rs`** (mismos ayudantes que `solicitudes.rs`; si se repiten, moverlos a `tests/comun/solicitudes.rs` y declararlo con `mod` en ambos):
  - `flujo_completo_supervisor_y_rrhh_con_goce`: colaborador pide permiso de día "Cita médica" → supervisor lo ve en su bandeja → `aprobar-supervisor {"con_goce": false}` → `pendiente_rrhh`, `con_goce == false` → RRHH `aprobar-rrhh {"con_goce": true}` → `aprobada`, `con_goce == true`; eventos `solicitud_aprobada_supervisor` y `solicitud_aprobada`.
  - `supervisor_de_otro_departamento_no_ve_ni_aprueba`: su bandeja está vacía y `aprobar-supervisor` → 404; colaborador → `aprobar-rrhh` 403.
  - `rechazo_exige_motivo_y_el_solicitante_lo_ve`: `{"motivo": "  "}` → 400 `motivo_obligatorio`; con motivo → `rechazada` y `GET …/mias` trae `motivo_rechazo`.
  - `aprobar_el_ultimo_cupo_devuelve_a_las_que_compiten`: límite por día 1; A pide 01–05/03, B pide 03/03 y C pide 08/03 (no compite); supervisor aprueba A y B; RRHH aprueba A → B queda `devuelta` con `mensaje_devolucion == "El día 03/03/2027 ya no está disponible en tu departamento. Ajusta las fechas y vuelve a enviarla."`, C sigue `pendiente_rrhh`; evento `solicitud_devuelta`. Con límite 2, nadie se devuelve.
  - `franja_llena_devuelve_solo_permisos_por_horas_de_esa_franja`: límite por hora 1; A 09:00–10:00 y B 09:30–11:00 del 02/03 y C vacaciones 02/03 (otra persona); aprobar A → B `devuelta` con el mensaje de la franja de las 09:30; C sigue pendiente (regla 10).
  - `rrhh_no_puede_aprobar_por_encima_del_limite`: con el día lleno y una pendiente que quedó sin devolver (insertada con SQL directo), `aprobar-rrhh` → 409 `cupo_lleno`.
  - `bandeja_rrhh_en_orden_de_llegada_con_aviso_total`: tres pendientes enviadas en orden → `orden_de_llegada` 1, 2, 3; con 1 vacación aprobada y 1 permiso por horas aprobado ese día, el aviso de una nueva solicitud de ese día dice `personas == 3`.
  - `huerfanas_sin_supervisor_las_decide_rrhh` (Review Focus 4): pendiente del supervisor; se quita el supervisor del departamento (`UPDATE departamentos SET supervisor_id = NULL`); aparece en la bandeja RRHH y `aprobar-rrhh` → `aprobada`.
  - `dos_aprobaciones_simultaneas_sobre_el_ultimo_cupo` (Review Focus 1): límite 1, A y B en `pendiente_rrhh` el 03/03, dos sesiones de RRHH; `tokio::join!` de los dos `aprobar-rrhh` → exactamente una respuesta 200; la otra 409; en la base hay **1** aprobada ese día y la otra solicitud está `devuelta`. Repetir el ciclo 5 veces con días distintos para que la carrera sea real.
- [x] **Step 2: Correr y ver que fallan** — `cargo test --test aprobaciones`.
- [x] **Step 3: Implementar** las rutas y `aprobaciones.rs`.
- [x] **Step 4: Correr todo** — `cargo test` (incluida `--test solicitudes`, ahora la autoaprobación devuelve) y clippy → PASS.
- [x] **Step 5: Commit** — `feat(solicitudes): aprobación en dos niveles, devolución automática y aviso de total`.

---

### Task 4: Integración con organización — regla 11 y cambio de departamento ✓

**Files:**
- Modify: `api/src/departamentos/repo.rs` (`ocupacion_aprobada_futura`), `api/src/usuarios/servicio.rs`, `api/src/solicitudes/repo.rs`, `api/tests/departamentos.rs`, `api/tests/usuarios.rs`

**Interfaces:**
- Consumes: `solicitudes::repo::{ocupacion_por_dia, ocupacion_por_franja}` o una consulta equivalente, `reglas::MENSAJE_CAMBIO_DE_DEPARTAMENTO`.
- Produces:
  - `ocupacion_aprobada_futura(conexion, departamento_id, desde)`: días y franjas con fecha `>= desde` de solicitudes **aprobadas** del departamento, con personas distintas; se quita el comentario de "rebanada 2".
  - `solicitudes::repo::devolver_pendientes_de(conexion, solicitante_id, mensaje) -> Vec<u64>` (bloquea con `FOR UPDATE` y pasa a `devuelta`).
  - En `usuarios::servicio::editar`, si `se_muda`: después de `quitar_supervisor_auditado`, bloquear el departamento **anterior** y devolver las pendientes de esa persona con `MENSAJE_CAMBIO_DE_DEPARTAMENTO`; auditar `solicitud_devuelta` por cada una (actor = quien edita). Las aprobadas no se tocan (siguen contando en el departamento original).
- [x] **Step 1: Pruebas:**
  - En `departamentos.rs`, `no_se_puede_bajar_el_limite_por_debajo_de_lo_aprobado`: límite por día 2; dos autoaprobaciones de RRHH (dos personas de RRHH del departamento) el 03/03 → `PUT …/limites {1,1}` → 409 `limite_menor_que_aprobado` con mensaje que contiene `03/03/2027 (2 personas)`; `{2,1}` → 200.
  - En `usuarios.rs`, `cambiar_de_departamento_devuelve_las_pendientes`: colaborador con una pendiente y una aprobada; el Admin lo mueve → la pendiente queda `devuelta` con `"Cambiaste de departamento; vuelve a enviarla."`, la aprobada sigue `aprobada` con su `departamento_id` original; evento `solicitud_devuelta`.
- [x] **Step 2: Correr y ver que fallan.**
- [x] **Step 3: Implementar.**
- [x] **Step 4: Correr todo** — `cargo test` y clippy → PASS.
- [x] **Step 5: Commit** — `feat(organizacion): regla 11 con aprobaciones reales y devolución al cambiar de departamento`.

---

### Task 5: Web — Mis solicitudes y formulario con días bloqueados ✓

**Files:**
- Create: `app/lib/solicitudes/{solicitudes_api,mis_solicitudes,pantalla_mis_solicitudes,formulario_solicitud}.dart`, `app/test/solicitudes/{formulario_solicitud_test,pantalla_mis_solicitudes_test}.dart`
- Modify: `app/lib/usuarios/roles.dart`, `app/lib/navegacion/rutas.dart`, `app/lib/navegacion/barra_superior.dart`, `app/test/navegacion/rutas_test.dart`

**Interfaces:**
- Consumes: la API de las Tareas 2 y 3; `CatalogosApi.tiposPermiso()` de la rebanada 1.
- Produces:
  - `Solicitud.fromJson` (todos los campos de `SolicitudPublica`; `ordenDeLlegada` y `avisoTotal` opcionales para la bandeja), `Disponibilidad.fromJson` con `DiaDisponible` y el método `bool seleccionable(DateTime dia, String tipo)`: vacaciones → no seleccionable solo si `lleno`; permisos de día → además `!laborable || feriado`; permiso por horas → igual que permiso de día (las franjas llenas se avisan al elegir horas).
  - `SolicitudesApi { mias(), disponibilidad(DateTime desde, DateTime hasta), crear(Map<String, Object?>), reenviar(int id, Map<String, Object?>), cancelar(int id), bandejaSupervisor(), bandejaRrhh(), aprobarSupervisor(int id, {bool? conGoce}), aprobarRrhh(int id, {bool? conGoce}), rechazar(int id, String motivo) }` y `solicitudesApiProvider`.
  - `misSolicitudesProvider` (`AsyncNotifierProvider.autoDispose`, sin reintentos, `recargar()`), igual que `listaDepartamentosProvider`.
  - `roles.dart`: `const rolesQueSolicitan = {'colaborador', 'supervisor', 'rrhh'};` y `const rolesQueAprueban = {'supervisor', 'rrhh'};`. Rutas `/solicitudes` (rolesQueSolicitan) y `/aprobaciones` (rolesQueAprueban; la Tarea 6 la llena, hasta entonces `Text('Próximamente')`). Menú: *Mis solicitudes* y *Aprobaciones*.
  - Etiquetas: tipos `Vacaciones`, `Permiso de día`, `Permiso por horas`; estados `Pendiente del supervisor`, `Pendiente de RRHH`, `Aprobada`, `Rechazada`, `Devuelta`, `Cancelada`.
- Pantalla *Mis solicitudes*: botón *Nueva solicitud*; tabla *Tipo, Fechas (DD/MM/AAAA, o fecha + "HH:MM–HH:MM"), Estado, Goce, Detalle (motivo de rechazo o mensaje de devolución), Acciones*: *Cancelar* (pendientes, devueltas, y aprobadas con inicio futuro; con confirmación) y *Ajustar y reenviar* (devueltas; abre el formulario precargado).
- Formulario (diálogo): `SegmentedButton` o desplegable de tipo; desplegable *Tipo de permiso* (solo permisos, solo activos); *Fecha de inicio* / *Fecha de fin* con `showDatePicker(selectableDayPredicate: disponibilidad.seleccionable)` sobre los próximos 366 días (la disponibilidad se pide al abrir); en permiso por horas, *Desde* y *Hasta* con horas de 30 min dentro del horario de ese día, y un aviso si alguna franja elegida está llena; *Comentario* opcional (máximo 300). Si el rango elegido incluye un día lleno, se muestra *"El día DD/MM/AAAA ya no tiene cupo en tu departamento. Ajusta las fechas."* sin enviar. Ante 400/409 muestra el `mensaje` de la API dentro del diálogo.
- [x] **Step 1: Pruebas de widgets** (`MockClient` como en `pantalla_departamentos_test.dart`):
  - `seleccionable_bloquea_llenos_y_no_laborables` (prueba de la clase `Disponibilidad`): con `03` lleno y `06` no laborable: vacaciones → 03 no, 06 sí; permiso de día → 03 no, 06 no.
  - `mis_solicitudes_muestra_estado_y_mensaje_de_devolucion`: una devuelta muestra *Devuelta*, el mensaje y el botón *Ajustar y reenviar*; una rechazada muestra su motivo.
  - `pedir_vacaciones_envia_las_fechas_y_recarga`: el registro de peticiones contiene `GET /api/solicitudes/disponibilidad`, `POST /api/solicitudes` (cuerpo con `tipo == "vacaciones"`) y luego `GET /api/solicitudes/mias`. (Las fechas se fijan con una función de prueba del formulario, p. ej. pasando `fechaInicial` y `fechaFinal` iniciales al widget, para no manejar el calendario en la prueba.)
  - `dia_no_disponible_muestra_el_mensaje_de_la_api`: el POST responde 409 `dia_no_disponible` → el diálogo sigue abierto con el mensaje.
  - `cancelar_pide_confirmacion_y_envia`: `POST /api/solicitudes/7/cancelar`.
  - En `rutas_test.dart`: `gerencia_no_entra_a_solicitudes_y_colaborador_no_entra_a_aprobaciones`.
- [x] **Step 2: Correr y ver que fallan** — `Push-Location app; flutter test; Pop-Location`.
- [x] **Step 3: Implementar.**
- [x] **Step 4: Correr** — `flutter test` y `flutter analyze` sin avisos.
- [x] **Step 5: Commit** — `feat(app): mis solicitudes y formulario con días y franjas bloqueados`.

---

### Task 6: Web — bandeja de aprobaciones (supervisor y RRHH) ✓

**Files:**
- Create: `app/lib/solicitudes/{bandeja,pantalla_aprobaciones,dialogo_aprobar,dialogo_rechazar}.dart`, `app/test/solicitudes/pantalla_aprobaciones_test.dart`
- Modify: `app/lib/navegacion/rutas.dart` (reemplazar el "Próximamente")

**Interfaces:**
- Consumes: `SolicitudesApi` (Tarea 5).
- Produces: `bandejaProvider` (`AsyncNotifierProvider.autoDispose`; según el rol de la sesión llama a `bandejaSupervisor()` o `bandejaRrhh()`; `recargar()`).
- Pantalla *Aprobaciones*: título *Bandeja del supervisor* o *Aprobación final de RRHH*; tabla *Orden* (solo RRHH), *Persona, Departamento, Tipo, Fechas, Enviada (DD/MM/AAAA HH:MM, hora de Panamá), Total fuera* (solo RRHH: *"3 personas fuera el 03/03/2027"* o con la franja), *Acciones* (*Aprobar*, *Rechazar*). Lista vacía → *"No hay solicitudes pendientes."*
- *Aprobar* (diálogo): resumen de la solicitud; en permisos un `SwitchListTile` *Con goce de sueldo* precargado con `conGoce`; en RRHH el aviso de total en un recuadro de advertencia (no bloquea). Ante 409 (`cupo_lleno`, `transicion_invalida`) muestra el mensaje y al cerrar recarga la bandeja.
- *Rechazar* (diálogo): campo *Motivo* obligatorio (máximo 300); vacío → no envía y muestra *"Escribe el motivo del rechazo."*.
- [x] **Step 1: Pruebas de widgets:**
  - `rrhh_ve_orden_de_llegada_y_total_fuera`: dos solicitudes con `orden_de_llegada` 1 y 2 y `aviso_total {fecha:"2027-03-03", franja:null, personas:3}` → se ven *1*, *2* y *3 personas fuera el 03/03/2027*.
  - `supervisor_aprueba_permiso_sin_goce`: el POST a `/api/solicitudes/5/aprobar-supervisor` lleva `{"con_goce": false}` tras apagar el interruptor; luego se pide de nuevo la bandeja.
  - `rechazar_sin_motivo_no_envia`: no hay POST a `/rechazar`; con motivo sí, con `{"motivo": "Cierre de mes"}`.
  - `cupo_lleno_muestra_el_mensaje`: `aprobar-rrhh` responde 409 `cupo_lleno` → se ve el mensaje.
- [x] **Step 2: Correr y ver que fallan.**
- [x] **Step 3: Implementar.**
- [x] **Step 4: Correr** — `flutter test` y `flutter analyze` sin avisos.
- [x] **Step 5: Commit** — `feat(app): bandeja de aprobaciones del supervisor y de RRHH`.

---

### Task 7: QA de punta a punta, documentación y verificación final ✓

**Files:**
- Create: `QA/pruebas/05-solicitudes-y-cupos.spec.ts`, `QA/ayudas/fechas.ts`
- Modify: `QA/ayudas/pantallas.ts` (objetos de página `PantallaMisSolicitudes`, `PantallaAprobaciones`), `QA/ayudas/entorno.ts` (personas nuevas), `README.md` (qué se puede hacer en esta rebanada), este plan (marcar ✓) y la issue #3 (casillas)

- [x] **Step 1: `QA/ayudas/fechas.ts`:** `proximoDiaLaborable(desdeDias: number): Date` — el primer lunes a viernes a partir de hoy + `desdeDias` que no sea feriado fijo de Panamá (lista de §6.4), y `formatoDDMMAAAA(fecha)`.
- [x] **Step 2: Escribir el recorrido** (estilo de `04-organizacion-rrhh.spec.ts`, en serie, contextos separados por persona): el Admin crea RRHH *Raúl*, supervisor *Sonia* y colaboradores *Ana* y *Beto*; RRHH crea *Operaciones* (límites 1/1, horario por defecto) y el Admin ubica a los cuatro; RRHH asigna a Sonia como supervisora. Ana pide vacaciones de un día `D` (≥ 30 días adelante) y Beto pide permiso de día *Cita médica* ese mismo día. Sonia ve las dos en su bandeja, aprueba la de Beto **sin goce** y la de Ana. RRHH ve las dos en orden de llegada (Ana 1, Beto 2) con el total de personas fuera, aprueba la de Ana → la de Beto desaparece de su bandeja. Beto ve su solicitud *Devuelta* con *"El día DD/MM/AAAA ya no está disponible en tu departamento…"*, abre *Ajustar y reenviar* y el día `D` no se puede elegir en el calendario; elige `D+1 laborable` y la reenvía (*Pendiente del supervisor*). Ana cancela su vacación aprobada (*Cancelada*). La auditoría contiene `solicitud_creada`, `solicitud_aprobada_supervisor`, `solicitud_aprobada`, `solicitud_devuelta`, `solicitud_reenviada` y `solicitud_cancelada`.
- [x] **Step 3: Correr** — `.\QA\correr.ps1` → todas las pruebas (01–05) en verde.
- [x] **Step 4: Verificación final** — `cargo test`, clippy y `cargo deny check` (en Docker, comandos del README), `flutter test`, `flutter analyze`.
- [x] **Step 5: Commit** (sin push ni PR) — `test(qa): recorrido de solicitudes y cupos de punta a punta`; marcar ✓ en este plan. El push, el PR con "Closes #3" y el cierre de la issue se hacen **cuando Gabriel lo apruebe**.
