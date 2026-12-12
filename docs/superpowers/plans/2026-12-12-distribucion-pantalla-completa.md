# Distribución a pantalla completa — plan de implementación

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** que Inicio, Calendario y las pantallas con tabla usen todo el ancho y no se vean vacías.

**Architecture:** solo cambia la web (`app/lib`). Hay dos piezas compartidas nuevas: `calendario/calendario_con_detalle.dart`, que pone el detalle del día al lado de la cuadrícula o lo abre en un diálogo si no cabe, y una altura mínima con texto vacío en `tema/tabla_desplazable.dart`. Cada pantalla solo cambia cómo se acomoda; los datos y los providers siguen igual.

**Tech Stack:** Flutter web 3.50.1 (Riverpod, `material_ui`), pruebas con `flutter_test`, E2E con Playwright en `QA/`.

**Spec:** `docs/superpowers/specs/2026-12-12-distribucion-pantalla-completa-design.md`

## Global Constraints

- Se trabaja en el worktree `C:\Users\Gabriel_Garcia\Documents\calendario_empresarial-ui`, rama `distribucion-pantalla-completa`. Nunca en el árbol principal.
- Nombres y comentarios en español. Cada archivo nuevo lleva una cabecera con el patrón (p. ej. "Widget de presentación sin estado").
- Esquinas rectas. Nada exclusivo del navegador.
- Pruebas: `MARIADB_ROOT_PASSWORD=x MARIADB_PASSWORD=x docker compose run --rm flutter sh -c "flutter pub get && flutter test && flutter analyze"` desde la raíz del worktree. No ejecutar `flutter test` fuera de Docker.
- `dart format -l 120` solo en los archivos que se toquen.
- El tamaño de pantalla por defecto en `flutter_test` es 800×600 (angosto): las pruebas de siempre ejercen el camino angosto (diálogo, todo apilado) y deben seguir pasando sin cambios. Las pruebas nuevas del camino ancho fijan el tamaño con `tester.view.physicalSize = const Size(1600, 1000); tester.view.devicePixelRatio = 1;` y `addTearDown(tester.view.reset)`.
- Commit y `git push -u origin distribucion-pantalla-completa` al final de cada tarea.

## Review Focus

1. Cambiar de mes (o de semana) con un día elegido que queda fuera del rango: el panel invita a elegir un día y no muestra datos viejos. Lo prueba la Tarea 2.
2. Ancho justo en el límite: si el panel no cabe junto a la cuadrícula (menos de 700 + 16 + 320 px), se usa el diálogo, sin desplazamiento horizontal raro. Lo prueba la Tarea 2.
3. Tabla vacía y luego con filas: el texto vacío desaparece y la tabla sigue ocupando todo el ancho. Lo prueba la Tarea 1.
4. Inicio para Gerencia o Admin (no solicitan): sin Mi portal no hay dos columnas y la pantalla sigue como hoy. Lo prueba la Tarea 3.
5. Detalle en Inicio con un día de muchas personas: el panel se desplaza dentro de sí y no estira la tarjeta del calendario. Lo prueba la Tarea 2 (40 personas).

---

### Tarea 1: Tablas de tamaño estándar y botón debajo del título

**Files:**
- Modify: `app/lib/tema/tabla_desplazable.dart`
- Modify: `app/lib/usuarios/pantalla_usuarios.dart`, `app/lib/departamentos/pantalla_departamentos.dart`, `app/lib/feriados/pantalla_feriados.dart`, `app/lib/solicitudes/pantalla_mis_solicitudes.dart`
- Test: `app/test/tema/tabla_desplazable_test.dart` (nuevo) y las pruebas de esas cuatro pantallas

**Interfaces:**
- Produces: `TablaDesplazable({required List<DataColumn> columnas, required List<DataRow> filas, bool mostrarCasillas = true, String? textoSinFilas, double alturaMinima = 0})` y `const double alturaMinimaTabla = 320;` en `tema/tabla_desplazable.dart`. Con `textoSinFilas` y sin filas, debajo de los encabezados se muestra ese texto centrado. `alturaMinima` es la altura mínima de la tarjeta. Quienes ya la usan no cambian.

- [ ] **Paso 1: pruebas que fallan** en `tabla_desplazable_test.dart`:
  - `'sin filas muestra el texto vacío y respeta la altura mínima'`: con `filas: []`, `textoSinFilas: 'Todavía no hay feriados.'` y `alturaMinima: alturaMinimaTabla` → `find.text('Todavía no hay feriados.')` aparece y `tester.getSize(find.byType(Card)).height >= 320`.
  - `'con filas no muestra el texto vacío y llena el ancho'`: con una fila → el texto no aparece y el ancho de `DataTable` es igual al de la `Card` menos sus márgenes (ancho de la superficie 1600).
- [ ] **Paso 2:** correr las pruebas y ver que fallan porque los parámetros no existen.
- [ ] **Paso 3:** implementar los parámetros en `TablaDesplazable`.
- [ ] **Paso 4:** en las cuatro pantallas, reemplazar el `Row(mainAxisAlignment: spaceBetween, …)` por una `Column` con el título, `SizedBox(height: 12)` y el botón. En Feriados el selector de año va debajo del botón. Cambiar la `Card` + `DataTable` propia de cada una por `TablaDesplazable(…, alturaMinima: alturaMinimaTabla, textoSinFilas: …)`, con los mismos `columnSpacing`/`horizontalMargin` que ya usa. Textos vacíos: Usuarios "Todavía no hay usuarios.", Departamentos "Todavía no hay departamentos.", Feriados "No hay feriados en este año.", Mis solicitudes "Todavía no tienes solicitudes.". Si una pantalla ya muestra su propio texto vacío fuera de la tabla, se quita para que no salga dos veces.
- [ ] **Paso 5:** agregar a la prueba de cada pantalla `'el botón principal queda debajo del título'`: `tester.getTopLeft(find.text('<botón>')).dy > tester.getBottomLeft(find.text('<título>')).dy`. En la prueba de Mis solicitudes agregar `'sin solicitudes muestra el texto vacío'`.
- [ ] **Paso 6:** correr las pruebas de Flutter (comando de Global Constraints). Esperado: todo verde y `No issues found!`.
- [ ] **Paso 7:** commit `feat(web): tablas de tamaño estándar y botón debajo del título` y push.

### Tarea 2: Detalle del día al lado de la cuadrícula

**Files:**
- Modify: `app/lib/calendario/dialogo_dia.dart` (separar el contenido)
- Create: `app/lib/calendario/detalle_dia.dart`, `app/lib/calendario/calendario_con_detalle.dart`
- Modify: `app/lib/calendario/pantalla_calendario.dart`, `app/lib/mi_portal/disponibilidad_equipo.dart`
- Test: `app/test/calendario/calendario_con_detalle_test.dart` (nuevo), `app/test/calendario/pantalla_calendario_test.dart`, `app/test/mi_portal/disponibilidad_equipo_test.dart`

**Interfaces:**
- Produces, en `detalle_dia.dart`: `DetalleDia({required DateTime dia, required CalendarioEquipo calendario})`, el contenido que hoy está dentro de `DialogoDia` (feriado, "N personas fuera", filas de eventos; `_FilaEvento` se mueve aquí). `DialogoDia` queda como `AlertDialog(title, scrollable, content: SizedBox(width: 420, child: DetalleDia(...)), actions: [Cerrar])`, igual que hoy por fuera.
- Produces, en `calendario_con_detalle.dart`:
  - `const double anchoPanelDetalle = 320;` `const double anchoMinimoCuadricula = 700;` (mover aquí el `_anchoMinimo` de `cuadricula_dias.dart` e importarlo allá) y `const double separacionPanel = 16;`.
  - `CalendarioConDetalle({required CalendarioEquipo calendario, required DateTime? diaElegido, required void Function(DateTime dia) alElegirDia, required Widget Function(void Function(DateTime dia) alElegirDia) cuadricula})`. Con un `LayoutBuilder`: si `maxWidth >= anchoMinimoCuadricula + separacionPanel + anchoPanelDetalle`, pone en una `Row` (arriba) la cuadrícula en un `Expanded` y un panel de `anchoPanelDetalle`. Si no, construye solo la cuadrícula, y al elegir un día llama a `alElegirDia(dia)` y abre `DialogoDia` con `showDialog`.
  - El panel es un `Semantics(container: true, label: 'Detalle del día', explicitChildNodes: true)` con borde y fondo de tarjeta, título `'${diaYMes(dia)} de ${dia.year}'` y `DetalleDia` dentro de un desplazable con alto máximo igual al de la cuadrícula: usar `IntrinsicHeight` o un alto máximo fijo de 560 px, lo que no rompa la cuadrícula. Si `diaElegido == null`, el panel solo dice "Elige un día para ver quién está fuera.".
- Quien lo usa le pasa `diaElegido` **ya filtrado**: `null` si el día no está en los días visibles.

- [ ] **Paso 1: pruebas que fallan** en `calendario_con_detalle_test.dart`, con datos de `test/calendario/apoyo_calendario.dart`:
  - `'en pantalla ancha el detalle va al lado y no abre diálogo'`: superficie 1600×1000. Tocar un día con un evento → `find.bySemanticsLabel('Detalle del día')` existe, contiene el nombre de la persona y `find.byType(AlertDialog)` no encuentra nada.
  - `'sin día elegido invita a elegir uno'`: con `diaElegido: null` → aparece "Elige un día para ver quién está fuera.".
  - `'si no cabe abre el diálogo'`: superficie de 1000 px de ancho, menos que 700 + 16 + 320 sumando el relleno. Tocar un día → `AlertDialog` con el nombre. No hay panel.
  - `'el panel se desplaza con 40 personas'`: 40 eventos el mismo día, en ancho → el alto del panel es menor o igual que el de la cuadrícula y `scrollUntilVisible` encuentra 'Persona numero 39'.
- [ ] **Paso 2:** correr y ver que fallan porque `CalendarioConDetalle` no existe.
- [ ] **Paso 3:** crear `detalle_dia.dart`, adelgazar `dialogo_dia.dart` y crear `calendario_con_detalle.dart`.
- [ ] **Paso 4:** en `pantalla_calendario.dart`, quitar `_anchoMaximo` y el `Center` + `ConstrainedBox`. `_elegido` arranca en `_hoy` y `_irAHoy` lo pone en `_hoy`. En vez de `null`, `_abrirDia` pasa a `setState(() => _elegido = dia)`. Dentro de `construir`, envolver la vista en `CalendarioConDetalle`, con `diaElegido` = `_elegido` solo si está en `diasDelMes(_fecha)` (mes) o en `diasDeLaSemana(_fecha)` (semana). La lógica de Mes → Semana no cambia.
- [ ] **Paso 5:** en `disponibilidad_equipo.dart`, agregar `DateTime? _elegido = _hoy` (o `late`), `setState` al elegir y `CalendarioConDetalle` con `diaElegido` filtrado por `diasDelMes(_mes)`.
- [ ] **Paso 6:** agregar `'al cambiar de mes el panel invita a elegir un día'` en `pantalla_calendario_test.dart`: en ancho, tocar un día, pulsar "Siguiente" → aparece el texto de invitación. Agregar `'en ancho la tarjeta muestra hoy en el panel'` en `disponibilidad_equipo_test.dart`. Las pruebas de siempre (800×600) siguen viendo `AlertDialog`.
- [ ] **Paso 7:** correr las pruebas de Flutter. Esperado: todo verde y `No issues found!`.
- [ ] **Paso 8:** commit `feat(web): detalle del día al lado del calendario` y push.

### Tarea 3: Inicio a todo el ancho con Mi portal en columna

**Files:**
- Modify: `app/lib/inicio/pantalla_inicio.dart`, `app/lib/mi_portal/mi_portal.dart`, `app/lib/mi_portal/tarjetas_saldo.dart`
- Test: `app/test/mi_portal/mi_portal_test.dart`

**Interfaces:**
- Consumes: `DisponibilidadEquipo` de la Tarea 2, sin cambios en su constructor.
- Produces: `TarjetasSaldo({…, bool enColumna = false})`: con `true` va una tarjeta por fila, con la misma separación. `const double anchoDosColumnas = 1000;` y `const double anchoColumnaSaldo = 300;` en `mi_portal.dart`.

- [ ] **Paso 1: pruebas que fallan** en `mi_portal_test.dart`, con superficie 1600×1000:
  - `'en ancho las tarjetas van en columna a la izquierda del calendario'`: las cuatro etiquetas tienen la misma `dx` y `dy` creciente (Disponibles < Acumulados < Tomados < En trámite), y la `dx` de 'Disponibilidad de equipo' es mayor que la del borde derecho de 'Disponibles'.
  - `'en ancho Últimas solicitudes va debajo del calendario, a la derecha'`: la `dx` de 'Últimas solicitudes' es igual a la de 'Disponibilidad de equipo' y su `dy` es mayor.
  - Las pruebas de siempre (800×600) siguen viendo todo apilado.
- [ ] **Paso 2:** correr y ver que fallan.
- [ ] **Paso 3:** en `pantalla_inicio.dart`, quitar `_anchoMaximo`, el `Center` y el `ConstrainedBox`; el resto queda igual. En `mi_portal.dart`, un `LayoutBuilder`: si `maxWidth >= anchoDosColumnas`, `Row(crossAxisAlignment: start)` con un `SizedBox(width: anchoColumnaSaldo)` que contiene "Mi portal", el saldo con `TarjetasSaldo(enColumna: true)`, la nota, los botones y los ajustes; luego `SizedBox(width: 24)` y un `Expanded(Column[DisponibilidadEquipo, 24, UltimasSolicitudes])`. Si no cabe, la columna de hoy. En `_ContenidoSaldo`, que reciba `enColumna`.
- [ ] **Paso 4:** agregar `'Gerencia no ve Mi portal ni dos columnas'` si no existe ya una prueba equivalente en `test/inicio` o `test/navegacion`. Si existe, solo comprobar que sigue verde.
- [ ] **Paso 5:** correr las pruebas de Flutter. Esperado: todo verde y `No issues found!`.
- [ ] **Paso 6:** commit `feat(web): Inicio a todo el ancho con Mi portal en columna` y push.

### Tarea 4: QA E2E con el nuevo detalle del día

**Files:**
- Modify: `QA/ayudas/pantallas.ts` (`CuadriculaDelCalendario.abrirDia`, `DialogoDelDia`)
- Test: `QA/pruebas/08-calendario.spec.ts`, `QA/pruebas/09-ausencias-y-horas-extra.spec.ts` y todas las demás

**Interfaces:**
- Produces: `DialogoDelDia` se renombra a `DetalleDelDia`. Su raíz es `this.pagina.getByRole('alertdialog').or(<panel con etiqueta 'Detalle del día'>)`: comprobar con el inspector qué rol y nombre le da Flutter web al `Semantics` (`getByRole('group', { name: 'Detalle del día' })` o `getByLabel`). `cerrar()` hace clic en "Cerrar" solo si es diálogo; si es panel, no hace nada. A 1280 px la pantalla Calendario usa el panel y la tarjeta de Inicio usa el diálogo.

- [ ] **Paso 1:** correr `.\QA\correr.ps1 -Pruebas 08-calendario,09-ausencias-y-horas-extra` y anotar qué falla, que debería ser lo que busca el `alertdialog`.
- [ ] **Paso 2:** actualizar el Page Object como dice Interfaces y renombrar sus usos en las specs.
- [ ] **Paso 3:** agregar a `08-calendario.spec.ts` `'el detalle del día se ve al lado en la pantalla Calendario'`: abrir un día con alguien fuera → el panel muestra su nombre y no hay `alertdialog`.
- [ ] **Paso 4:** correr `.\QA\correr.ps1` completo. Esperado: las specs 01–14 más la nueva, en verde.
- [ ] **Paso 5:** commit `test(qa): detalle del día como panel o diálogo` y push.
