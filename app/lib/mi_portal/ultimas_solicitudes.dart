// Widget de presentación: las 5 solicitudes más recientes de la persona dentro de Mi portal.

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../solicitudes/mis_solicitudes.dart';
import '../solicitudes/solicitudes_api.dart';

/// Cuántas solicitudes se muestran.
const _cantidadVisible = 5;

class UltimasSolicitudes extends ConsumerWidget {
  const UltimasSolicitudes({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final solicitudes = ref.watch(misSolicitudesProvider);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Text('Últimas solicitudes', style: Theme.of(context).textTheme.titleMedium),
        const SizedBox(height: 8),
        solicitudes.when(
          loading: () => const LinearProgressIndicator(),
          error: (_, _) => Row(
            children: [
              const Flexible(child: Text('No se pudieron cargar tus solicitudes.')),
              TextButton(
                onPressed: () => ref.read(misSolicitudesProvider.notifier).recargar(),
                child: const Text('Reintentar'),
              ),
            ],
          ),
          data: (lista) => lista.isEmpty
              ? const Text('Todavía no tienes solicitudes.')
              : Card(
                  margin: EdgeInsets.zero,
                  child: Column(
                    children: [for (final solicitud in lista.take(_cantidadVisible)) _Fila(solicitud: solicitud)],
                  ),
                ),
        ),
      ],
    );
  }
}

class _Fila extends StatelessWidget {
  final Solicitud solicitud;

  const _Fila({required this.solicitud});

  @override
  Widget build(BuildContext context) {
    return ListTile(
      dense: true,
      title: Text('${etiquetasDeTipoSolicitud[solicitud.tipo] ?? solicitud.tipo} · ${solicitud.textoDeFechas}'),
      trailing: Text(etiquetasDeEstadoSolicitud[solicitud.estado] ?? solicitud.estado),
    );
  }
}
