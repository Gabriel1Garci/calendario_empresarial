// Widget de presentación reutilizable: tarjeta con una `DataTable` que llena el ancho cuando cabe y se desplaza
// en horizontal cuando no. El desplazamiento vertical lo pone quien la usa.

import 'package:material_ui/material_ui.dart';

class TablaDesplazable extends StatelessWidget {
  final List<DataColumn> columnas;
  final List<DataRow> filas;

  /// Con `false` no se dibujan las casillas de selección aunque las filas tengan `onSelectChanged` (clic en la fila).
  final bool mostrarCasillas;

  const TablaDesplazable({super.key, required this.columnas, required this.filas, this.mostrarCasillas = true});

  @override
  Widget build(BuildContext context) => Card(
    child: LayoutBuilder(
      builder: (context, restricciones) => SingleChildScrollView(
        scrollDirection: Axis.horizontal,
        child: ConstrainedBox(
          constraints: BoxConstraints(minWidth: restricciones.maxWidth),
          child: DataTable(
            columnSpacing: 28,
            horizontalMargin: 20,
            showCheckboxColumn: mostrarCasillas,
            columns: columnas,
            rows: filas,
          ),
        ),
      ),
    ),
  );
}
