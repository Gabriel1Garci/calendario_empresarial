# Rebanada 4 — Calendario: Plan de implementación

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Cada persona ve en un calendario, por mes o por semana, quién está fuera: colaborador y supervisor ven su departamento; RRHH y Gerencia, toda la empresa con filtro por departamento.

**Architecture:** Un solo endpoint de lectura, `GET /api/calendario`, en un módulo nuevo `api/src/calendario/` (rutas → servicio → repo, reglas puras aparte). La API entrega cada evento con **las fechas que ocupa ya calculadas** y sin los datos que quien consulta no puede ver; la web solo pinta. El servicio junta listas de eventos, una por fuente: hoy solo solicitudes; la rebanada 5 agregará ausencias, tardanzas y horas extra sin cambiar el contrato. En Flutter: `app/lib/calendario/`, con la vista de mes reutilizada en *Mi portal*.

**Tech Stack:** el mismo de las rebanadas 0–3. **No se agrega ninguna dependencia** ni migración.

**Spec:** [diseño](../specs/2026-11-26-gestio-libre-design.md) §3, §6.3, §6.4, §7. Issue: #5. Referencia visual: Stitch, "Portal de Días y Balance – Escritorio" (solo lo visual; sus cifras y reglas no).

## Global Constraints

- Siguen vigentes las Global Constraints de las rebanadas [0](2026-11-26-rebanada-0-base.md), [1](2026-11-27-rebanada-1-organizacion.md), [2](2026-11-28-rebanada-2-solicitudes.md) y [3](2026-11-28-rebanada-3-saldo.md): español, identificadores sin tildes, patrón nombrado en la cabecera de cada archivo, comentario de una línea en cada función pública, SQL solo con `.bind()`, errores `{"error","mensaje"}`, Rust compilado y probado dentro de Docker, "hoy" con `fechas::hoy_en_panama()`.
- Solo lectura: no bloquea filas, no audita, no cambia el orden de bloqueo.
- **La privacidad la aplica la API.** Ocultar algo solo en la web no cuenta.
- Esquinas rectas (decisión de Gabriel) y nada exclusivo del navegador (después habrá app de escritorio).
- Rama `rebanada-4-calendario`; un commit por tarea y `git push` después de cada commit.
- **Reparto:** Sonnet programa y prueba, Haiku lee, Opus revisa el diff y la evidencia antes de cada commit.

## Review Focus

1. **Un colaborador pide `departamento_id` de otro departamento** cambiando la URL → 403, sin datos. → Tarea 1.
2. **El motivo de un permiso de un compañero** (*Incapacidad CSS*, *Duelo*) no viaja en la respuesta, ni siquiera escondido. → Tarea 1.
3. **Unas vacaciones que empiezan antes de la ventana y terminan después** aparecen en todos los días visibles, también al cruzar de año. → Tareas 1 y 2.
4. **Una persona cambia de departamento con vacaciones aprobadas:** las sigue viendo en su calendario, aunque el cupo quede en el departamento anterior (§6.3, regla 12). → Tarea 1.
5. **Cambiar de mes rápido o con la API caída:** nunca queda pintado un mes con los datos de otro; el error se ve y se puede reintentar. → Tarea 3.

## Decisiones de este plan

Confirmadas por Gabriel el 2026-11-29: las tres primeras (solo aprobadas, motivo privado y vacaciones también en fines de semana y feriados).

Los puntos de "Qué incluye" de la issue #5 se cubren así: *vista de mes y semana* → Tareas 2 y 3; *colores por tipo* → Tarea 2; *alcance por rol* → Tareas 1 y 3.

- **Solo solicitudes aprobadas.** El calendario responde "quién está fuera"; las pendientes siguen en *Mis solicitudes* y en las bandejas.
- **Privacidad:** los compañeros y Gerencia ven *Permiso*, sin el motivo. El motivo (tipo de permiso) lo ven la propia persona, **su** supervisor (el asignado al departamento; tener el rol supervisor no basta) y RRHH. El comentario y el goce de sueldo no salen en el calendario para nadie.
- **Vacaciones** se pintan todos los días calendario del rango, porque así se descuentan (§6.4). Los **permisos**, solo en los días que ocupan cupo (ni feriados ni días no laborables).
- **Departamento de un evento** = el guardado en la solicitud, el mismo con el que se cuenta el cupo. Las solicitudes propias aparecen siempre.
- No aparecen personas **inactivas** ni el **Admin** (por si alguien cambió de rol con vacaciones aprobadas).
- **Día lleno** (candado): solo cuando se mira un departamento concreto, con la misma regla que bloquea las solicitudes. Al ver toda la empresa no aplica.
- **RRHH** puede ver toda la empresa también en *Mi portal*. **Admin** no tiene calendario (§7).
- **La semana empieza en domingo**, como en Stitch.
- **Ausencia, tardanza y horas extra:** sus colores quedan definidos, pero no hay datos hasta la rebanada 5; la leyenda no los muestra todavía.

---

## Estructura de archivos

```
api/src/calendario/{mod,reglas,modelo,repo,servicio,rutas}.rs
api/src/solicitudes/servicio.rs          (modificar) extrae dias_disponibles para reutilizarla
api/src/feriados/repo.rs                 (modificar) feriados con nombre por rango
api/src/{lib,app}.rs                     (modificar)
api/tests/calendario.rs
app/lib/calendario/{calendario_api,fechas_calendario,estilo_evento,calendario_del_equipo}.dart
app/lib/calendario/{vista_mes,vista_semana,leyenda,dialogo_dia,pantalla_calendario}.dart
app/lib/mi_portal/{mi_portal,disponibilidad_equipo}.dart
app/lib/navegacion/{rutas,barra_superior}.dart, app/lib/usuarios/roles.dart  (modificar)
app/test/calendario/…
QA/pruebas/08-calendario.spec.ts, QA/ayudas/{pantallas,entorno}.ts
```

---

### Task 1: API del calendario

**Files:** Create `api/src/calendario/*.rs`, `api/tests/calendario.rs`; Modify `api/src/{lib,app}.rs`, `api/src/solicitudes/servicio.rs`, `api/src/feriados/repo.rs`.

**Interfaces (produce):**
- `GET /api/calendario?desde=&hasta=&departamento_id=` (colaborador, supervisor, rrhh, gerencia; admin → 403):
  ```json
  { "departamento": {"id": 2, "nombre": "Ventas"},
    "feriados": [{"fecha": "2027-03-01", "nombre": "…"}],
    "dias": [{"fecha": "2027-03-01", "laborable": true, "lleno": false}],
    "eventos": [{ "tipo": "permiso_horas", "persona": {"id": 7, "nombre_completo": "Ana Ruiz"},
                  "departamento": {"id": 2, "nombre": "Ventas"}, "fechas": ["2027-03-02"],
                  "hora_inicio": "09:00", "hora_fin": "11:00", "tipo_permiso": null, "es_mio": false }] }
  ```
  `departamento` es `null` y `dias` es `[]` al ver toda la empresa. Los eventos van por primera fecha, hora de inicio (los de día completo primero) y nombre. Solo feriados activos.
- Errores: rango invertido o de más de 62 días → 400 `rango_invalido`; colaborador o supervisor con `departamento_id` distinto del suyo → 403; sin departamento → el mismo error `sin_departamento` de solicitudes; RRHH o Gerencia con un departamento inexistente → 404.
- `calendario::reglas`:
  - `enum Alcance { Departamento(u64), Empresa }`
  - `alcance(rol: Rol, propio: Option<u64>, pedido: Option<u64>) -> Result<Alcance, ErrorApi>`
  - `ve_tipo_de_permiso(rol: Rol, es_mio: bool, es_su_supervisor: bool) -> bool`: lo propio, RRHH siempre, y el supervisor asignado al departamento del evento.
  - `fechas_visibles(tipo: TipoSolicitud, inicio: NaiveDate, fin: NaiveDate, dias_de_cupo: &[NaiveDate], desde: NaiveDate, hasta: NaiveDate) -> Vec<NaiveDate>`
- `calendario::repo::aprobadas_entre(conexion, alcance: &Alcance, actor_id: u64, desde, hasta) -> Result<Vec<SolicitudAprobada>, ErrorApi>`: une solicitudes, usuarios, departamentos y tipos de permiso; filtra `estado = 'aprobada'`, solapamiento (`fecha_inicio <= hasta AND fecha_fin >= desde`), `u.activo = TRUE`, `u.rol <> 'admin'` y (departamento del alcance **o** `solicitante_id = actor_id`).
- `calendario::repo::dias_de_cupo_de(conexion, solicitudes: &[u64], desde, hasta) -> Result<HashMap<u64, Vec<NaiveDate>>, ErrorApi>`: una sola consulta, fechas distintas y ordenadas (sin N+1).
- `solicitudes::servicio::dias_disponibles(conexion, departamento: &Departamento, desde, hasta) -> Result<Vec<DiaDisponible>, ErrorApi>`, extraída de `disponibilidad`, que pasa a usarla sin cambiar su respuesta.
- `feriados::repo::feriados_con_nombre_entre(ejecutor, desde, hasta) -> Result<Vec<(NaiveDate, String)>, ErrorApi>` (activos, por fecha).

- [x] **Step 1: Pruebas unitarias** en `reglas.rs`: `alcance_por_rol` (tabla: colaborador y supervisor sin pedir → el suyo; pidiendo el suyo → el suyo; otro → Prohibido; sin departamento → error; RRHH y Gerencia sin pedir → Empresa, pidiendo → ese), `quien_ve_el_motivo` (tabla completa de rol × propio × es su supervisor), `vacaciones_ocupan_todos_los_dias_del_rango` (2027-02-26..2027-03-08 en la ventana 03-01..03-07 → 7 fechas), `permiso_ocupa_solo_dias_de_cupo`.
- [x] **Step 2: Pruebas de integración** en `api/tests/calendario.rs`:
  - `colaborador_ve_solo_su_departamento` (hay aprobadas en dos departamentos).
  - `pedir_otro_departamento_da_403` (colaborador y supervisor).
  - `rrhh_y_gerencia_ven_todo_y_filtran` (y 404 con un departamento inexistente).
  - `admin_no_tiene_calendario` (403) y `sin_sesion_da_401`.
  - `solo_aparecen_las_aprobadas` (pendiente, rechazada, devuelta y cancelada no salen).
  - `el_motivo_del_permiso_es_privado` (compañero y Gerencia: `tipo_permiso` es `null` y el texto `"Incapacidad CSS"` no está en el cuerpo de la respuesta; la propia persona, su supervisor y RRHH lo ven).
  - `vacaciones_que_cruzan_la_ventana_y_el_anio` (2026-12-28..2027-01-05, ventana 2026-12-27..2027-01-02 → 6 fechas).
  - `permiso_por_horas_trae_horario` (09:00–11:00, una fecha).
  - `quien_cambia_de_departamento_conserva_lo_suyo`.
  - `otro_supervisor_del_departamento_no_ve_el_motivo`, `lo_propio_aparece_aunque_se_filtre_otro_departamento` y `evento_sin_dias_visibles_no_se_envia` (agregadas en la revisión).
  - `inactivos_y_admin_no_aparecen`.
  - `dia_lleno_igual_que_disponibilidad` (límite 1; mismo `lleno` que `/api/solicitudes/disponibilidad`).
  - `rango_invalido` (invertido, 63 días; 62 pasa) y `feriado_inactivo_no_aparece`.
- [x] **Step 3: Correr y ver que fallan** — `docker compose run --rm rust cargo test calendario`.
- [x] **Step 4: Implementar.**
- [x] **Step 5: `cargo test` completo y clippy sin avisos.** Las pruebas de disponibilidad existentes pasan sin tocarlas.
- [x] **Step 6: Commit** — `feat(api): calendario de quién está fuera, con alcance por rol`.

### Task 2: Web — modelo, fechas y estilos

**Files:** Create `app/lib/calendario/{calendario_api,fechas_calendario,estilo_evento}.dart`, `app/test/calendario/{calendario_api,fechas_calendario,estilo_evento}_test.dart`.

**Interfaces (produce):**
- `class EventoCalendario { String tipo; int personaId; String persona; String departamento; List<DateTime> fechas; String? horaInicio, horaFin, tipoPermiso; bool esMio; }`, `class DiaCalendario { DateTime fecha; bool laborable, lleno; }`, `class CalendarioEquipo { String? departamento; Map<DateTime, String> feriados; Map<DateTime, DiaCalendario> dias; List<EventoCalendario> eventosDe(DateTime dia); }`.
- `class CalendarioApi { Future<CalendarioEquipo> consultar(DateTime desde, DateTime hasta, {int? departamentoId}); }` y `calendarioApiProvider`.
- `fechas_calendario.dart` (funciones puras, sin hora y sin sumar `Duration`): `List<DateTime> diasDelMes(DateTime mes)` (semanas completas, de domingo a sábado), `List<DateTime> diasDeLaSemana(DateTime dia)`, `DateTime mesSiguiente(DateTime)`, `mesAnterior`, `String tituloDeMes(DateTime)` (*Marzo 2027*), `String tituloDeSemana(DateTime)` (*28 feb – 6 mar 2027*).
- `EstiloEvento estiloDeTipo(String tipo)` con etiqueta, icono, fondo y texto: vacaciones (verde, `colorSecundarioSuave`), permiso_dia y permiso_horas (celeste, `colorTerciarioSuave`), ausencia (rojo), tardanza (naranja), horas_extra (azul, `colorPrimarioSuave`), feriado (ámbar, `colorAdvertenciaSuave`). Un tipo desconocido recibe un estilo neutro, sin fallar.

- [x] **Step 1: Pruebas:** `marzo_2027_va_del_28_feb_al_3_abr` (35 días), `febrero_2026_tiene_4_semanas` (28 días), `mayo_2027_tiene_6_semanas` (42 días), `mes_siguiente_de_enero_31_es_febrero`, `diciembre_pasa_a_enero`, `semana_que_cruza_el_anio`, `evento_de_varios_dias_aparece_en_cada_uno`, `cada_tipo_tiene_color_distinto` (los dos permisos comparten el suyo), `contraste_de_texto_suficiente` (≥ 4.5 en todos los tipos), `tipo_desconocido_no_falla`.
- [x] **Step 2: Ver que fallan. Step 3: Implementar. Step 4: `flutter test` y `flutter analyze`.**
- [x] **Step 5: Commit** — `feat(app): modelo, fechas y colores del calendario`.

### Task 3: Web — pantalla Calendario (mes y semana)

**Files:** Create `app/lib/calendario/{calendario_del_equipo,vista_mes,vista_semana,leyenda,dialogo_dia,pantalla_calendario}.dart`, `app/test/calendario/pantalla_calendario_test.dart`; Modify `app/lib/navegacion/{rutas,barra_superior}.dart`, `app/lib/usuarios/roles.dart` y sus pruebas.

**Interfaces (produce):**
- `const rolesConCalendario = {'colaborador', 'supervisor', 'rrhh', 'gerencia'};` y `rolesQueVenTodaLaEmpresa = {'rrhh', 'gerencia'};`; ruta `/calendario`; entrada de menú *Calendario* después de *Inicio*.
- `calendarioDelEquipoProvider`: `FutureProvider.autoDispose.family` con clave `({DateTime desde, DateTime hasta, int? departamentoId})`. La clave evita pintar un mes con los datos de otro.
- `class VistaMes { const VistaMes({required DateTime mes, required CalendarioEquipo calendario, required void Function(DateTime) alElegirDia, DateTime? hoy}); }` y `VistaSemana` igual, con `DateTime dia`. Sin estado propio, para reutilizarlas en el portal.

**Pantalla:** barra con *Anterior*, *Hoy*, *Siguiente*, título, selector *Mes | Semana* y, para RRHH y Gerencia, el desplegable *Departamento* (primera opción: *Toda la empresa*). Leyenda: *Vacaciones*, *Permiso*, *Feriado* y, con departamento, *Día lleno*. Celda del mes: número, marca *HOY*, nombre del feriado, hasta 2 eventos (*Mis vacaciones* y *Mi permiso* si son propios; si no, el nombre) y *+N más*; los días de otro mes y los no laborables, atenuados; candado en los llenos. Al tocar un día se abre un diálogo con la lista completa: persona, tipo, horario, motivo si llega y, al ver toda la empresa, el departamento. La semana muestra siete columnas con todos los eventos y sus horas. Con menos de 700 px, la cuadrícula se desplaza en horizontal. Cada día es un botón accesible con etiqueta como *2 de marzo, 3 personas fuera*.

- [ ] **Step 1: Pruebas de widget:** `muestra_mes_con_eventos_y_feriado`, `mas_de_dos_eventos_muestra_mas_n_y_el_dialogo_los_lista`, `cambia_a_semana_y_muestra_las_horas`, `anterior_siguiente_y_hoy_piden_el_rango_correcto`, `rrhh_filtra_por_departamento`, `colaborador_no_ve_el_filtro`, `dia_lleno_con_candado`, `error_de_la_api_con_boton_reintentar`, `respuesta_lenta_de_un_mes_anterior_no_se_pinta` (con `Completer`), `sin_desbordes_a_360_y_1280_px`, `admin_no_entra_a_calendario` (ruta y menú), `gerencia_ve_inicio_y_calendario`.
- [ ] **Step 2: Ver que fallan. Step 3: Implementar. Step 4: `flutter test` y `flutter analyze`.**
- [ ] **Step 5: Commit** — `feat(app): pantalla Calendario con mes, semana y filtro`.

### Task 4: Web — Disponibilidad de equipo en Mi portal

**Files:** Create `app/lib/mi_portal/disponibilidad_equipo.dart`; Modify `app/lib/mi_portal/mi_portal.dart`, `app/test/mi_portal/mi_portal_test.dart`.

**Interfaces:** consume `VistaMes`, `Leyenda`, `calendarioDelEquipoProvider`. Produce `class DisponibilidadEquipo extends ConsumerStatefulWidget`: tarjeta *Disponibilidad de equipo* entre el saldo y *Últimas solicitudes*, con el mes actual, anterior y siguiente, y el enlace *Ver calendario completo*.

- [ ] **Step 1: Pruebas:** `portal_muestra_el_mes_del_equipo`, `si_el_calendario_falla_el_resto_del_portal_sigue` (saldo y solicitudes visibles), `sin_departamento_lo_explica`, `enlace_lleva_a_calendario`.
- [ ] **Step 2: Ver que fallan. Step 3: Implementar. Step 4: `flutter test` y `flutter analyze`.**
- [ ] **Step 5: Commit** — `feat(app): disponibilidad de equipo en Mi portal`.

### Task 5: QA de punta a punta, documentación y verificación final

**Files:** Create `QA/pruebas/08-calendario.spec.ts`; Modify `QA/ayudas/{pantallas,entorno}.ts`, `QA/README.md`, `README.md`, el diseño §7 (privacidad del motivo).

- [ ] **Step 1: Recorrido 08:** el admin crea a RRHH, una supervisora, dos colaboradores de un departamento, uno de otro y una persona de Gerencia; se aprueban vacaciones y un permiso. Se comprueba que: el compañero ve las vacaciones y *Permiso* sin el motivo; la supervisora ve el motivo; el del otro departamento no ve nada de ellos; RRHH filtra por departamento; Gerencia ve todo sin motivos y no tiene otras pantallas; la semana muestra las horas; al cancelar las vacaciones desaparecen; el admin no tiene el menú.
- [ ] **Step 2: Suite completa:** `.\QA\correr.ps1` (01–08), `cargo test`, clippy, `cargo deny`, `flutter test` y `flutter analyze`.
- [ ] **Step 3: Documentos, casillas de la issue #5, `MEMORY.md` y PR con `Closes #5`.**
- [ ] **Step 4: Commit** — `test(qa): recorrido 08 del calendario y documentos al día`.
