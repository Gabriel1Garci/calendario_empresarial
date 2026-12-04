// Widget de presentación reutilizable (también lo usará la bandeja): diálogo con el desglose de un registro de
// horas extra. Tabla de tramos con su fila de total y, debajo, las advertencias. En pantalla angosta la tabla se
// desplaza en horizontal. Sin monto (salario ausente) muestra "—".

import 'package:material_ui/material_ui.dart';

import '../feriados/feriados_api.dart';
import '../tema/tema.dart';
import 'horas_extra_api.dart';

const _etiquetasDePeriodo = {'diurno': 'Diurno', 'nocturno': 'Nocturno'};
const _etiquetasDeTipoDia = {'laborable': 'Laborable', 'descanso': 'Día libre', 'feriado': 'Feriado'};

/// Monto como se muestra: "B/. 21.25", o "—" si no hay.
String textoDeMonto(String? monto) => monto == null ? '—' : 'B/. $monto';

class DialogoDesglose extends StatelessWidget {
  final HorasExtra registro;

  const DialogoDesglose({super.key, required this.registro});

  DataRow _filaDeTramo(Tramo tramo) => DataRow(
    cells: [
      DataCell(Text(fechaParaPersonas(tramo.fecha))),
      DataCell(Text('${horaParaPersonas(tramo.inicio)} – ${horaParaPersonas(tramo.fin)}')),
      DataCell(Text(_etiquetasDePeriodo[tramo.periodo] ?? tramo.periodo)),
      DataCell(Text(_etiquetasDeTipoDia[tramo.tipoDia] ?? tramo.tipoDia)),
      DataCell(Text(tramo.horas)),
      DataCell(Text(tramo.factorArt33)),
      DataCell(Text(tramo.factorTotal)),
      DataCell(Text(tramo.excedeTope ? 'Excede el tope' : '')),
      DataCell(Text(textoDeMonto(tramo.monto))),
    ],
  );

  DataRow _filaDeTotal(Desglose desglose, TextStyle? negrita) => DataRow(
    cells: [
      DataCell(Text('Total', style: negrita)),
      for (var i = 0; i < 3; i++) const DataCell(Text('')),
      DataCell(Text('${desglose.totalHoras} h', style: negrita)),
      for (var i = 0; i < 3; i++) const DataCell(Text('')),
      DataCell(Text(textoDeMonto(desglose.totalMonto), style: negrita)),
    ],
  );

  @override
  Widget build(BuildContext context) {
    final tema = Theme.of(context);
    final desglose = registro.desglose;
    final negrita = tema.textTheme.bodyMedium?.copyWith(fontWeight: FontWeight.w700);
    return Dialog(
      shape: const RoundedRectangleBorder(),
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 960),
        child: Padding(
          padding: const EdgeInsets.all(24),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              // Cada texto con su propio nodo: si no, el lector de pantalla los funde con el resto del diálogo.
              Semantics(
                container: true,
                header: true,
                child: Text('Desglose de horas extra', style: tema.textTheme.titleLarge),
              ),
              const SizedBox(height: 4),
              Semantics(
                container: true,
                child: Text(registro.textoDeHorario, style: tema.textTheme.bodyMedium),
              ),
              const SizedBox(height: 16),
              if (desglose == null)
                const Text('Este registro no tiene desglose.')
              else
                Flexible(
                  child: SingleChildScrollView(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        SingleChildScrollView(
                          scrollDirection: Axis.horizontal,
                          child: DataTable(
                            columnSpacing: 24,
                            horizontalMargin: 12,
                            columns: const [
                              DataColumn(label: Text('Fecha')),
                              DataColumn(label: Text('Horario')),
                              DataColumn(label: Text('Período')),
                              DataColumn(label: Text('Tipo de día')),
                              DataColumn(label: Text('Horas'), numeric: true),
                              DataColumn(label: Text('Factor art. 33'), numeric: true),
                              DataColumn(label: Text('Factor total'), numeric: true),
                              DataColumn(label: Text('Tope')),
                              DataColumn(label: Text('Monto'), numeric: true),
                            ],
                            rows: [
                              for (final tramo in desglose.tramos) _filaDeTramo(tramo),
                              _filaDeTotal(desglose, negrita),
                            ],
                          ),
                        ),
                        for (final aviso in desglose.advertencias)
                          Padding(
                            padding: const EdgeInsets.only(top: 12),
                            child: Row(
                              crossAxisAlignment: CrossAxisAlignment.start,
                              children: [
                                const Icon(Icons.warning_amber, size: 18, color: colorAdvertenciaOscuro),
                                const SizedBox(width: 8),
                                Expanded(child: Text(aviso)),
                              ],
                            ),
                          ),
                      ],
                    ),
                  ),
                ),
              const SizedBox(height: 16),
              Align(
                alignment: Alignment.centerRight,
                child: TextButton(onPressed: () => Navigator.of(context).maybePop(), child: const Text('Cerrar')),
              ),
            ],
          ),
        ),
      ),
    );
  }
}
