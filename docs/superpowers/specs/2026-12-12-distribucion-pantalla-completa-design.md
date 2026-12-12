# Distribución a pantalla completa — diseño corto

Aprobado por Gabriel el 2026-12-12. Rama `distribucion-pantalla-completa` (desde `main`). Solo la web (`app/`) y las ayudas de QA; la API no cambia.

## Por qué

En pantallas anchas la app deja franjas en blanco a los lados y las tablas vacías se ven como cajitas sueltas. Gabriel quiere que el contenido use todo el ancho y que las páginas no se vean vacías.

## Qué cambia

1. **Sin ancho máximo.** Inicio y Calendario dejan de limitar el contenido a 1340 px (`_anchoMaximo`): ocupan todo el ancho con su relleno de siempre (24 px; 16 px en pantallas angostas).
2. **Inicio en dos columnas (Mi portal vertical).** Si quien entra solicita días y el contenido es ancho, el título "Mi portal" y las cuatro tarjetas del saldo van **una debajo de otra** en una columna fija a la izquierda, con la nota del saldo, los botones "Mis solicitudes" / "Aprobaciones" y los ajustes de RRHH. A la derecha, en el resto del ancho: "Disponibilidad de equipo" y debajo "Últimas solicitudes". En pantallas angostas se vuelve a apilar todo como hoy. El encabezado (fecha, saludo, rol y "Nueva solicitud") queda arriba, a todo el ancho.
3. **Detalle del día al lado, no en una ventana emergente.** En la pantalla Calendario y en la tarjeta de Inicio, tocar un día muestra su detalle (feriado, cuántas personas están fuera y la lista, igual que el diálogo de hoy) en un panel a la derecha de la cuadrícula. El panel está siempre visible: al entrar muestra hoy. Si el día elegido no está en el rango visible, invita a elegir un día. Si no cabe al lado (la cuadrícula necesita 700 px), se abre como ventana emergente, igual que hoy.
4. **Botón debajo del título.** En Usuarios, Departamentos, Feriados y Mis solicitudes, el botón principal ("Nuevo usuario", "Nuevo departamento", "Agregar feriado", "Nueva solicitud") pasa del extremo derecho a una línea propia debajo del título. En Feriados el selector de año queda debajo del botón.
5. **Tablas de tamaño estándar.** En esas cuatro pantallas la tabla ocupa todo el ancho y tiene una altura mínima. Si no hay filas, muestra un texto como "Todavía no tienes solicitudes." en vez de quedarse solo con los encabezados.

## Enfoques considerados

- **Elegido:** cambiar cada pantalla, con piezas compartidas donde se repiten: el detalle del día como un widget usado por el panel y por el diálogo, y la tabla con altura mínima y texto vacío dentro de `tema/tabla_desplazable.dart`.
- Descartado: quitar el límite en `MarcoPantalla` para todas las pantallas a la vez. Solo Inicio y Calendario tienen límite, y las demás no se verían distintas.
- Descartado: el panel lateral solo en la pantalla Calendario. Gabriel aprobó también la tarjeta de Inicio, que hoy abre la misma ventana emergente.

## Restricciones

- Código en español con nombres claros y el patrón nombrado en la cabecera de cada archivo nuevo ([[codigo-legible]]).
- Esquinas rectas. No usar nada exclusivo del navegador: la app también será de escritorio.
- Pruebas de Flutter y `flutter analyze` solo en Docker. `dart format -l 120` solo en los archivos que se toquen.
- QA (viewport 1280×800): actualizar los Page Objects (`QA/ayudas/pantallas.ts`, `DialogoDelDia`) para que encuentren el detalle del día como panel o como diálogo. Las specs 01–14 deben seguir pasando.

## Lo que decide quien lo construye

Los anchos exactos (columna izquierda de unos 300 px, panel de unos 320 px, cuándo se pasa a dos columnas), la altura mínima de las tablas y el nombre del contenedor accesible del panel (por ejemplo "Detalle del día").
