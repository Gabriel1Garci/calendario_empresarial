### Task 2: Detalle del día al lado de la cuadrícula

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

