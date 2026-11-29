// Widget de presentación: las cuatro tarjetas del saldo (Disponibles, Acumulados, Tomados, En trámite).
// Cada tarjeta expone su etiqueta y su número juntos al lector de pantalla ("Disponibles: 8.64 días").

import 'package:material_ui/material_ui.dart';

import '../saldo/saldo_api.dart';

/// Ancho de cada tarjeta; con 400 px de pantalla caben dos por fila y en pantallas anchas las cuatro.
const double _anchoTarjeta = 168;

class TarjetasSaldo extends StatelessWidget {
  final SaldoDias saldo;

  const TarjetasSaldo({super.key, required this.saldo});

  @override
  Widget build(BuildContext context) {
    return Wrap(
      spacing: 12,
      runSpacing: 12,
      children: [
        _TarjetaSaldo(etiqueta: 'Disponibles', dias: saldo.disponibles, enError: saldo.esNegativo),
        _TarjetaSaldo(etiqueta: 'Acumulados', dias: saldo.acumulados),
        _TarjetaSaldo(etiqueta: 'Tomados', dias: saldo.tomados),
        _TarjetaSaldo(etiqueta: 'En trámite', dias: saldo.enTramite),
      ],
    );
  }
}

class _TarjetaSaldo extends StatelessWidget {
  final String etiqueta;
  final String dias;

  /// Pinta el número con el color de error (saldo negativo).
  final bool enError;

  const _TarjetaSaldo({required this.etiqueta, required this.dias, this.enError = false});

  @override
  Widget build(BuildContext context) {
    final tema = Theme.of(context);
    final color = enError ? tema.colorScheme.error : null;
    return SizedBox(
      width: _anchoTarjeta,
      // `excludeSemantics` evita que se lean por separado la etiqueta y el número.
      child: Semantics(
        container: true,
        excludeSemantics: true,
        label: '$etiqueta: $dias días',
        child: Card(
          margin: EdgeInsets.zero,
          child: Padding(
            padding: const EdgeInsets.all(16),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(etiqueta, style: tema.textTheme.labelLarge, maxLines: 1, overflow: TextOverflow.ellipsis),
                const SizedBox(height: 8),
                Text(
                  dias,
                  style: tema.textTheme.headlineMedium?.copyWith(color: color),
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                ),
                Text('días', style: tema.textTheme.bodySmall),
              ],
            ),
          ),
        ),
      ),
    );
  }
}
