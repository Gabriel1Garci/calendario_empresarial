// Widget de presentación reutilizable: tarjeta con una `DataTable` que llena el ancho cuando cabe y se desplaza
// en horizontal cuando no. El desplazamiento vertical lo pone quien la usa.

import 'package:material_ui/material_ui.dart';

class TablaDesplazable extends StatelessWidget {
  final List<DataColumn> columnas;
  final List<DataRow> filas;

  const TablaDesplazable({super.key, required this.columnas, required this.filas});

  @override
  Widget build(BuildContext context) => Card(
    child: LayoutBuilder(
      builder: (context, restricciones) => SingleChildScrollView(
        scrollDirection: Axis.horizontal,
        child: ConstrainedBox(
          constraints: BoxConstraints(minWidth: restricciones.maxWidth),
          child: DataTable(columnSpacing: 28, horizontalMargin: 20, columns: columnas, rows: filas),
        ),
      ),
    ),
  );
}
