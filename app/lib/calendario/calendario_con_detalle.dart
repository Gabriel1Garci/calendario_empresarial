// Widget de presentación sin estado: reparte el espacio entre la cuadrícula del calendario y el detalle del día.
// Si cabe (cuadrícula de al menos `anchoMinimoCuadricula` + separación + panel) pone el detalle en un panel a la
// derecha, siempre visible; si no, deja solo la cuadrícula y al tocar un día abre `DialogoDia`.
// El día elegido y su cambio los maneja quien lo usa; aquí solo se decide cómo se muestra.
// Alto del panel: máximo fijo de `altoMaximoPanel` con desplazamiento interno, para no estirar la cuadrícula.

import 'package:material_ui/material_ui.dart';

import 'calendario_api.dart';
import 'detalle_dia.dart';
import 'dialogo_dia.dart';
import 'etiqueta_dia.dart';

const double anchoPanelDetalle = 320;
const double anchoMinimoCuadricula = 700;
const double separacionPanel = 16;

/// Alto máximo del panel; si el detalle es más largo se desplaza por dentro.
const double altoMaximoPanel = 560;

class CalendarioConDetalle extends StatelessWidget {
  final CalendarioEquipo calendario;

  /// Día que muestra el panel; `null` si no hay ninguno o no está entre los días visibles.
  final DateTime? diaElegido;

  /// Se llama al tocar un día, con o sin panel, para que quien lo usa recuerde el día elegido.
  final void Function(DateTime dia) alElegirDia;

  /// Construye la cuadrícula (mes o semana) con la función que debe llamar al tocar un día.
  final Widget Function(void Function(DateTime dia) alElegirDia) cuadricula;

  const CalendarioConDetalle({
    super.key,
    required this.calendario,
    required this.diaElegido,
    required this.alElegirDia,
    required this.cuadricula,
  });

  void _abrirDialogo(BuildContext context, DateTime dia) {
    showDialog<void>(
      context: context,
      builder: (_) => DialogoDia(dia: dia, calendario: calendario),
    );
  }

  @override
  Widget build(BuildContext context) {
    return LayoutBuilder(
      builder: (context, restricciones) {
        final cabePanel = restricciones.maxWidth >= anchoMinimoCuadricula + separacionPanel + anchoPanelDetalle;
        if (!cabePanel) {
          return cuadricula((dia) {
            alElegirDia(dia);
            _abrirDialogo(context, dia);
          });
        }
        return Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Expanded(child: cuadricula(alElegirDia)),
            const SizedBox(width: separacionPanel),
            SizedBox(
              width: anchoPanelDetalle,
              child: _PanelDetalle(dia: diaElegido, calendario: calendario),
            ),
          ],
        );
      },
    );
  }
}

/// La tarjeta del panel: título con la fecha y el detalle, o la invitación a elegir un día.
class _PanelDetalle extends StatelessWidget {
  final DateTime? dia;
  final CalendarioEquipo calendario;

  const _PanelDetalle({required this.dia, required this.calendario});

  @override
  Widget build(BuildContext context) {
    final tema = Theme.of(context);
    final elegido = dia;
    return Semantics(
      container: true,
      label: 'Detalle del día',
      explicitChildNodes: true,
      child: ConstrainedBox(
        key: const ValueKey('panel-detalle-dia'),
        constraints: const BoxConstraints(maxHeight: altoMaximoPanel),
        child: DecoratedBox(
          decoration: BoxDecoration(
            color: tema.cardColor,
            border: Border.all(color: tema.dividerColor),
          ),
          child: Padding(
            padding: const EdgeInsets.all(16),
            child: elegido == null
                ? const Text('Elige un día para ver quién está fuera.')
                : Column(
                    mainAxisSize: MainAxisSize.min,
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Text(
                        '${diaYMes(elegido)} de ${elegido.year}',
                        style: tema.textTheme.titleMedium!.copyWith(fontWeight: FontWeight.w700),
                      ),
                      const SizedBox(height: 12),
                      Flexible(
                        child: SingleChildScrollView(
                          child: DetalleDia(dia: elegido, calendario: calendario),
                        ),
                      ),
                    ],
                  ),
          ),
        ),
      ),
    );
  }
}
