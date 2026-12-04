// Widget de presentación: desplegable de motivos activos del catálogo más "Otro" (valor `motivoOtro`).
// Si el catálogo no carga, muestra el error con su botón para reintentar.

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../catalogos/catalogos_api.dart';

/// Valor del desplegable que significa "Otro" (ningún motivo del catálogo tiene id 0).
const motivoOtro = 0;

class SelectorMotivo extends ConsumerWidget {
  /// Id del motivo elegido, `motivoOtro` o `null` si aún no hay.
  final int? motivoId;
  final ValueChanged<int?> alCambiar;

  const SelectorMotivo({super.key, required this.motivoId, required this.alCambiar});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    return ref
        .watch(motivosProvider)
        .when(
          loading: () => const Padding(padding: EdgeInsets.all(8), child: LinearProgressIndicator()),
          error: (_, _) => Row(
            children: [
              const Expanded(child: Text('No se pudieron cargar los motivos.')),
              TextButton(onPressed: () => ref.invalidate(motivosProvider), child: const Text('Reintentar')),
            ],
          ),
          data: (lista) {
            final activos = lista.where((motivo) => motivo.activo).toList();
            final conocido = motivoId == motivoOtro || activos.any((motivo) => motivo.id == motivoId);
            return Semantics(
              container: true,
              child: DropdownButtonFormField<int>(
                isExpanded: true,
                initialValue: conocido ? motivoId : null,
                decoration: const InputDecoration(labelText: 'Motivo'),
                items: [
                  for (final motivo in activos) DropdownMenuItem(value: motivo.id, child: Text(motivo.nombre)),
                  const DropdownMenuItem(value: motivoOtro, child: Text('Otro')),
                ],
                onChanged: alCambiar,
                validator: (id) => id == null ? 'Elige un motivo' : null,
              ),
            );
          },
        );
  }
}
