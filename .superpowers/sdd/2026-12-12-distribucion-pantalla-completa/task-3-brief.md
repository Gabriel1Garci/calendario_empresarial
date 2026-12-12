### Task 3: Inicio a todo el ancho con Mi portal en columna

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

