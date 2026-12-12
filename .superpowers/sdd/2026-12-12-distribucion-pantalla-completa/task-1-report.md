# Task 1 - Reporte
- RED: `flutter test test/tema/tabla_desplazable_test.dart` fallo por `alturaMinimaTabla` y parametros `textoSinFilas`/`alturaMinima` inexistentes.
- GREEN: `flutter test` (suite completa) y `flutter analyze` -> No issues found!
- Archivos: tema/tabla_desplazable.dart (+ alturaMinimaTabla, textoSinFilas, alturaMinima y, extra, separacionColumnas, margenHorizontal, pie); las 4 pantallas; pruebas nuevas/ajustadas.
- Extras: Usuarios conserva su barra de paginacion como `pie` y sus 16/12 de espaciado. Se cambio la prueba de Usuarios "la tarjeta se ajusta al ancho de la tabla" por "llena el ancho" (el nuevo diseno lo contradice).
- Duda: la paginacion de Usuarios aun dice "Sin usuarios registrados" ademas de "Todavia no hay usuarios." sin filas.

## Fix report
- Usuarios: con `pagina.total == 0` ya no se muestra la barra de paginacion (pie null); se quito el texto "Sin usuarios registrados". Solo queda "Todavia no hay usuarios." en la tabla. Ninguna prueba dependia del texto.
- tabla_desplazable_test.dart usa `alturaMinimaTabla` en vez de 320.
- test/usuarios + test/tema: +38 All tests passed!; flutter analyze: No issues found!
