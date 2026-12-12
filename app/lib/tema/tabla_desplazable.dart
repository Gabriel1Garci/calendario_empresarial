// Widget de presentación reutilizable: tarjeta con una `DataTable` que llena el ancho cuando cabe y se desplaza
// en horizontal cuando no. El desplazamiento vertical lo pone quien la usa. Todas las tablas comparten una altura
// mínima y, sin filas, muestran un texto debajo de los encabezados.

import 'package:material_ui/material_ui.dart';

/// Altura mínima estándar de la tarjeta de una tabla, para que no se vea chica cuando tiene pocas filas.
const double alturaMinimaTabla = 320;

class TablaDesplazable extends StatelessWidget {
  final List<DataColumn> columnas;
  final List<DataRow> filas;

  /// Con `false` no se dibujan las casillas de selección aunque las filas tengan `onSelectChanged` (clic en la fila).
  final bool mostrarCasillas;

  /// Texto centrado debajo de los encabezados cuando `filas` está vacía. Sin él, solo se ven los encabezados.
  final String? textoSinFilas;

  /// Altura mínima de la tarjeta.
  final double alturaMinima;

  /// Separación entre columnas y margen horizontal de la tabla.
  final double separacionColumnas;
  final double margenHorizontal;

  /// Contenido opcional al pie de la tarjeta, debajo de la tabla (por ejemplo, la paginación).
  final Widget? pie;

  const TablaDesplazable({
    super.key,
    required this.columnas,
    required this.filas,
    this.mostrarCasillas = true,
    this.textoSinFilas,
    this.alturaMinima = 0,
    this.separacionColumnas = 28,
    this.margenHorizontal = 20,
    this.pie,
  });

  @override
  Widget build(BuildContext context) => Card(
    child: ConstrainedBox(
      constraints: BoxConstraints(minHeight: alturaMinima),
      child: LayoutBuilder(
        builder: (context, restricciones) => Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            SingleChildScrollView(
              scrollDirection: Axis.horizontal,
              child: ConstrainedBox(
                constraints: BoxConstraints(minWidth: restricciones.maxWidth),
                child: DataTable(
                  columnSpacing: separacionColumnas,
                  horizontalMargin: margenHorizontal,
                  showCheckboxColumn: mostrarCasillas,
                  columns: columnas,
                  rows: filas,
                ),
              ),
            ),
            if (filas.isEmpty && textoSinFilas != null)
              SizedBox(
                width: restricciones.maxWidth,
                child: Padding(
                  padding: const EdgeInsets.symmetric(vertical: 32, horizontal: 16),
                  child: Text(textoSinFilas!, textAlign: TextAlign.center),
                ),
              ),
            if (pie != null) SingleChildScrollView(scrollDirection: Axis.horizontal, child: pie),
          ],
        ),
      ),
    ),
  );
}
