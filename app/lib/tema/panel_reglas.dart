// Widget de presentación reutilizable: panel informativo "Cómo funciona" con una lista de reglas.
// Lo usan Ausencias y tardanzas y Horas extra; cada una aporta su lista.

import 'package:material_ui/material_ui.dart';

import 'tema.dart';

/// Tarjeta con título "Cómo funciona" y una regla por línea, cada una con su marca.
class PanelReglas extends StatelessWidget {
  final List<String> reglas;

  const PanelReglas({super.key, required this.reglas});

  @override
  Widget build(BuildContext context) {
    final tema = Theme.of(context);
    return Card(
      child: Padding(
        padding: const EdgeInsets.all(24),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Row(
              children: [
                const Icon(Icons.info_outline, color: colorPrimario),
                const SizedBox(width: 8),
                Expanded(child: Text('Cómo funciona', style: tema.textTheme.titleMedium)),
              ],
            ),
            const SizedBox(height: 12),
            for (final regla in reglas)
              Padding(
                padding: const EdgeInsets.only(bottom: 10),
                child: Row(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    const Padding(padding: EdgeInsets.only(top: 2, right: 8), child: Icon(Icons.check, size: 16)),
                    Expanded(child: Text(regla, style: tema.textTheme.bodyMedium)),
                  ],
                ),
              ),
          ],
        ),
      ),
    );
  }
}
