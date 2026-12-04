// Widget de presentación: tabla de solo lectura del historial de horas extra. Cada fila muestra el horario, el
// total, el estado (con el motivo si la rechazaron) y, cuando hay desglose, el botón "Ver desglose".

import 'package:material_ui/material_ui.dart';

import '../tema/texto_recortado.dart';
import 'dialogo_desglose.dart';
import 'etiqueta_estado_horas_extra.dart';
import 'horas_extra_api.dart';

class TablaHorasExtra extends StatelessWidget {
  final List<HorasExtra> registros;

  /// Texto cuando la lista está vacía.
  final String textoVacio;

  const TablaHorasExtra({super.key, required this.registros, required this.textoVacio});

  Widget _estado(BuildContext context, HorasExtra registro) {
    final motivo = registro.motivoRechazo;
    return Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        EtiquetaEstadoHorasExtra(estado: registro.estado),
        if (motivo != null && motivo.isNotEmpty)
          TextoRecortado(texto: motivo, estilo: Theme.of(context).textTheme.bodySmall),
      ],
    );
  }

  Widget _desglose(BuildContext context, HorasExtra registro) => registro.desglose == null
      ? const SizedBox.shrink()
      : TextButton(
          onPressed: () => showDialog<void>(context: context, builder: (_) => DialogoDesglose(registro: registro)),
          child: const Text('Ver desglose'),
        );

  DataRow _fila(BuildContext context, HorasExtra registro) => DataRow(
    cells: [
      DataCell(Text(registro.textoDeHorario)),
      DataCell(Text(registro.textoDeDuracion)),
      DataCell(_estado(context, registro)),
      DataCell(_desglose(context, registro)),
    ],
  );

  @override
  Widget build(BuildContext context) {
    if (registros.isEmpty) {
      return SizedBox(
        width: double.infinity,
        child: Card(
          child: Padding(padding: const EdgeInsets.all(20), child: Text(textoVacio)),
        ),
      );
    }
    return Card(
      child: LayoutBuilder(
        builder: (context, restricciones) => SingleChildScrollView(
          scrollDirection: Axis.horizontal,
          // La tabla llena la tarjeta cuando cabe y se desplaza en horizontal cuando no.
          child: ConstrainedBox(
            constraints: BoxConstraints(minWidth: restricciones.maxWidth),
            child: DataTable(
              columnSpacing: 28,
              horizontalMargin: 20,
              columns: const [
                DataColumn(label: Text('Fecha y horario')),
                DataColumn(label: Text('Total')),
                DataColumn(label: Text('Estado')),
                DataColumn(label: Text('Detalle')),
              ],
              rows: [for (final registro in registros) _fila(context, registro)],
            ),
          ),
        ),
      ),
    );
  }
}
