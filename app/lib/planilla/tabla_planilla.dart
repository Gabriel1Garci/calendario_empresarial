// Widget de presentación (reutiliza TablaDesplazable): la tabla de la planilla, una fila por persona. Un clic en la fila abre su detalle.

import 'package:material_ui/material_ui.dart';

import '../tema/tabla_desplazable.dart';
import '../tema/tema.dart';
import 'planilla_api.dart';

/// Tabla de la planilla: una fila por persona, sin casillas; el clic en la fila llama a `alElegir`.
class TablaPlanilla extends StatelessWidget {
  final List<ReciboResumen> recibos;
  final void Function(ReciboResumen recibo) alElegir;

  const TablaPlanilla({super.key, required this.recibos, required this.alElegir});

  DataRow _fila(ReciboResumen r) => DataRow(
    onSelectChanged: (_) => alElegir(r),
    cells: [
      DataCell(Text(r.persona.nombreCompleto)),
      DataCell(Text(r.cedula)),
      DataCell(Text(r.departamento ?? '—')),
      DataCell(Text(r.salarioMensual == null ? '—' : dinero(r.salarioMensual!))),
      DataCell(Text(r.diasPagables)),
      DataCell(Text(dinero(r.totalIngresos))),
      DataCell(Text(dinero(r.totalDescuentos))),
      DataCell(Text(dinero(r.deducciones))),
      DataCell(Text(dinero(r.neto), style: r.neto.startsWith('-') ? const TextStyle(color: colorError) : null)),
      DataCell(
        r.advertencias.isEmpty
            ? const SizedBox.shrink()
            : Tooltip(
                message: r.advertencias.join('\n'),
                child: const Icon(Icons.warning_amber, color: colorAdvertencia, size: 20),
              ),
      ),
    ],
  );

  @override
  Widget build(BuildContext context) => TablaDesplazable(
    mostrarCasillas: false,
    columnas: const [
      DataColumn(label: Text('Nombre')),
      DataColumn(label: Text('Cédula')),
      DataColumn(label: Text('Departamento')),
      DataColumn(label: Text('Salario')),
      DataColumn(label: Text('Días')),
      DataColumn(label: Text('Total ingresos')),
      DataColumn(label: Text('Total descuentos')),
      DataColumn(label: Text('Deducciones')),
      DataColumn(label: Text('Neto a pagar')),
      DataColumn(label: Text('Avisos')),
    ],
    filas: [for (final r in recibos) _fila(r)],
  );
}
