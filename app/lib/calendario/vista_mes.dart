// Widget de presentación sin estado: el mes en semanas completas (domingo a sábado). Recibe todo por parámetros
// (mes, datos, qué hacer al elegir un día) para poder reutilizarse en Mi portal.

import 'package:material_ui/material_ui.dart';

import 'calendario_api.dart';
import 'celda_dia.dart';
import 'cuadricula_dias.dart';
import 'fechas_calendario.dart';

/// Alto mínimo de cada fila del mes. La fila crece solo si una celda necesita más (feriado + 2 eventos + "+N más" en
/// una celda angosta), así nunca hay desbordes y lo normal se ve compacto y uniforme.
const _altoDeFila = 112.0;

/// Eventos que se listan en la celda antes de resumir el resto en "+N más".
const _eventosPorCelda = 2;

class VistaMes extends StatelessWidget {
  /// Cualquier día del mes que se muestra.
  final DateTime mes;
  final CalendarioEquipo calendario;
  final void Function(DateTime) alElegirDia;

  /// Día que se dibuja con borde (el elegido cuando el detalle está en un panel); `null` si ninguno.
  final DateTime? diaElegido;

  /// Para pruebas; sin él se usa la fecha de hoy.
  final DateTime? hoy;

  const VistaMes({
    super.key,
    required this.mes,
    required this.calendario,
    required this.alElegirDia,
    this.hoy,
    this.diaElegido,
  });

  @override
  Widget build(BuildContext context) {
    final dias = diasDelMes(mes);
    // Con texto grande las filas crecen en proporción para que el contenido siga cabiendo.
    final alto = MediaQuery.textScalerOf(context).scale(_altoDeFila);
    final hoyLocal = soloFecha(hoy ?? DateTime.now());
    final posicionDeHoy = dias.indexOf(hoyLocal);
    return CuadriculaDias(
      alto: alto,
      crece: true,
      columnaInicial: posicionDeHoy < 0 ? null : posicionDeHoy % 7,
      semanas: [for (var i = 0; i < dias.length; i += 7) dias.sublist(i, i + 7)],
      construirCelda: (dia) => CeldaDia(
        dia: dia,
        calendario: calendario,
        hoy: hoyLocal,
        delMes: dia.month == mes.month,
        maxEventos: _eventosPorCelda,
        marcado: dia == diaElegido,
        alElegir: alElegirDia,
      ),
    );
  }
}
