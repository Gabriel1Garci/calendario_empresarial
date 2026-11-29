// Widget de presentación sin estado: una semana (domingo a sábado) con todos los eventos de cada día y sus horas.

import 'package:material_ui/material_ui.dart';

import 'calendario_api.dart';
import 'celda_dia.dart';
import 'cuadricula_dias.dart';
import 'fechas_calendario.dart';

/// Alto mínimo de cada columna; crece si un día tiene muchos eventos.
const _altoMinimo = 260.0;

class VistaSemana extends StatelessWidget {
  /// Cualquier día de la semana que se muestra.
  final DateTime dia;
  final CalendarioEquipo calendario;
  final void Function(DateTime) alElegirDia;

  /// Para pruebas; sin él se usa la fecha de hoy.
  final DateTime? hoy;

  const VistaSemana({super.key, required this.dia, required this.calendario, required this.alElegirDia, this.hoy});

  @override
  Widget build(BuildContext context) {
    final hoyLocal = soloFecha(hoy ?? DateTime.now());
    final dias = diasDeLaSemana(dia);
    return CuadriculaDias(
      alto: _altoMinimo,
      crece: true,
      semanas: [dias],
      columnaInicial: dias.contains(hoyLocal) ? dias.indexOf(hoyLocal) : null,
      construirCelda: (d) =>
          CeldaDia(dia: d, calendario: calendario, hoy: hoyLocal, delMes: true, detallada: true, alElegir: alElegirDia),
    );
  }
}
