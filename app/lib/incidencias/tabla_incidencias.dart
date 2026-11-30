// Widget de presentación: tabla de solo lectura de incidencias (el historial propio o el de un departamento).
// `mostrarPersona` agrega la columna con el nombre cuando la lista es de otras personas.

import 'package:material_ui/material_ui.dart';

import 'etiqueta_estado_incidencia.dart';
import 'incidencias_api.dart';
import '../tema/texto_recortado.dart';

class TablaIncidencias extends StatelessWidget {
  final List<Incidencia> incidencias;
  final bool mostrarPersona;

  /// Texto cuando la lista está vacía.
  final String textoVacio;

  const TablaIncidencias({super.key, required this.incidencias, required this.textoVacio, this.mostrarPersona = false});

  Widget _motivoYComentario(BuildContext context, Incidencia incidencia) {
    final comentario = incidencia.comentario;
    return Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        TextoRecortado(texto: incidencia.motivo ?? ''),
        if (comentario != null && comentario.isNotEmpty)
          TextoRecortado(texto: comentario, estilo: Theme.of(context).textTheme.bodySmall),
      ],
    );
  }

  DataRow _fila(BuildContext context, Incidencia incidencia) => DataRow(
    cells: [
      if (mostrarPersona) DataCell(Text(incidencia.persona.nombre)),
      DataCell(Text(etiquetasDeTipoIncidencia[incidencia.tipo] ?? incidencia.tipo)),
      DataCell(Text(incidencia.textoDeFechas)),
      DataCell(Text(incidencia.textoDeDuracion)),
      DataCell(_motivoYComentario(context, incidencia)),
      DataCell(EtiquetaEstadoIncidencia(estado: incidencia.estado)),
      DataCell(Text(incidencia.laRegistroOtro ? incidencia.registradaPor.nombre : '')),
    ],
  );

  @override
  Widget build(BuildContext context) {
    if (incidencias.isEmpty) {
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
              columns: [
                if (mostrarPersona) const DataColumn(label: Text('Persona')),
                const DataColumn(label: Text('Tipo')),
                const DataColumn(label: Text('Fechas')),
                const DataColumn(label: Text('Duración')),
                const DataColumn(label: Text('Motivo')),
                const DataColumn(label: Text('Estado')),
                const DataColumn(label: Text('Registrada por')),
              ],
              rows: [for (final incidencia in incidencias) _fila(context, incidencia)],
            ),
          ),
        ),
      ),
    );
  }
}
