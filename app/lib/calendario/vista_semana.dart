// Widget de presentación sin estado: una semana (domingo a sábado) con todos los eventos de cada día y sus horas.

import 'package:material_ui/material_ui.dart';

import 'calendario_api.dart';
import 'celda_dia.dart';
import 'cuadricula_dias.dart';
import 'fechas_calendario.dart';

/// Alto mínimo de cada columna; crece si un día tiene muchos eventos.
const altoMinimoSemana = 260.0;

/// Alto máximo del panel de detalle junto a la semana: lo que mide la cuadrícula (260 de celdas más el encabezado
/// de días, ~30), para que el panel no sea más alto que ella.
const altoMaximoPanelSemana = altoMinimoSemana + 40;

class VistaSemana extends StatelessWidget {
  /// Cualquier día de la semana que se muestra.
  final DateTime dia;
  final CalendarioEquipo calendario;
  final void Function(DateTime) alElegirDia;

  /// Día que se dibuja con borde (el elegido cuando el detalle está en un panel); `null` si ninguno.
  final DateTime? diaElegido;

  /// Para pruebas; sin él se usa la fecha de hoy.
  final DateTime? hoy;

  const VistaSemana({
    super.key,
    required this.dia,
    required this.calendario,
    required this.alElegirDia,
    this.hoy,
    this.diaElegido,
  });

  @override
  Widget build(BuildContext context) {
    final hoyLocal = soloFecha(hoy ?? DateTime.now());
    final dias = diasDeLaSemana(dia);
    return CuadriculaDias(
      alto: altoMinimoSemana,
      crece: true,
      semanas: [dias],
      columnaInicial: dias.contains(hoyLocal) ? dias.indexOf(hoyLocal) : null,
      construirCelda: (d) => CeldaDia(
        dia: d,
        calendario: calendario,
        hoy: hoyLocal,
        delMes: true,
        detallada: true,
        marcado: d == diaElegido,
        alElegir: alElegirDia,
      ),
    );
  }
}
