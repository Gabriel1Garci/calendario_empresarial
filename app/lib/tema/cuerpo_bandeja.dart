// Widget de presentación reutilizable: decide entre espera, error con Reintentar o la lista de una bandeja.
// Cada bandeja lo usa con su propio estado, así que una que falla no afecta a las demás.

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

class CuerpoBandeja<T> extends StatelessWidget {
  final AsyncValue<List<T>> estado;
  final VoidCallback alReintentar;
  final Widget Function(List<T> elementos) construir;

  const CuerpoBandeja({super.key, required this.estado, required this.alReintentar, required this.construir});

  @override
  Widget build(BuildContext context) => estado.when(
    loading: () => const Center(child: CircularProgressIndicator()),
    error: (_, _) => Center(
      child: Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          const Text('No se pudo cargar la bandeja.'),
          const SizedBox(height: 12),
          TextButton(onPressed: alReintentar, child: const Text('Reintentar')),
        ],
      ),
    ),
    data: construir,
  );
}
