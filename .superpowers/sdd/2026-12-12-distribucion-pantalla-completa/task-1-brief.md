### Task 1: Tablas de tamaño estándar y botón debajo del título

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

