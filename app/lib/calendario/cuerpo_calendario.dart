// Widget de presentación que decide entre tres estados (espera, error o datos) según el provider del rango.
// Lo comparten la pantalla Calendario y la tarjeta de Mi portal, para que ambas se comporten igual.

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../api/cliente_api.dart';
import 'calendario_api.dart';
import 'calendario_del_equipo.dart';

/// Lo que se ve bajo la barra: espera, error (con Reintentar) o la vista con los datos del rango pedido.
class CuerpoCalendario extends ConsumerWidget {
  final ClaveCalendario clave;
  final Widget Function(CalendarioEquipo calendario) construir;

  const CuerpoCalendario({super.key, required this.clave, required this.construir});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    // Cada rango tiene su propio provider: mientras carga uno nuevo no existe nada del anterior que pintar.
    return ref
        .watch(calendarioDelEquipoProvider(clave))
        .when(
          // Al reintentar se ve la espera en vez de seguir mostrando el error anterior.
          skipLoadingOnRefresh: false,
          loading: () => const SizedBox(height: 240, child: Center(child: CircularProgressIndicator())),
          error: (error, _) =>
              _Error(error: error, alReintentar: () => ref.invalidate(calendarioDelEquipoProvider(clave))),
          data: construir,
        );
  }
}

/// Mensaje de error. Si la API explica el problema con un 4xx (p. ej. sin departamento) se muestra su texto.
class _Error extends StatelessWidget {
  final Object error;
  final VoidCallback alReintentar;

  const _Error({required this.error, required this.alReintentar});

  @override
  Widget build(BuildContext context) {
    final apiExplica = error is ErrorApi && (error as ErrorApi).estado < 500;
    final sinDepartamento = error is ErrorApi && (error as ErrorApi).codigo == 'sin_departamento';
    return SizedBox(
      height: 240,
      child: Center(
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            Text(
              apiExplica ? (error as ErrorApi).mensaje : 'No se pudo cargar el calendario.',
              textAlign: TextAlign.center,
            ),
            if (!sinDepartamento) ...[
              const SizedBox(height: 12),
              TextButton(onPressed: alReintentar, child: const Text('Reintentar')),
            ],
          ],
        ),
      ),
    );
  }
}
