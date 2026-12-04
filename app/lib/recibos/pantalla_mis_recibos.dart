// Widget de presentación: pantalla "Mis recibos". Lista los recibos de las planillas cerradas de la persona
// (etiqueta y neto); "Ver" abre el recibo completo (`VistaRecibo`) en un diálogo con el botón "Descargar PDF".

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../navegacion/barra_superior.dart';
import '../planilla/planilla_api.dart';
import '../tema/error_con_reintento.dart';
import 'recibos_api.dart';
import 'vista_recibo.dart';

/// Pantalla "Mis recibos": uno por planilla cerrada, los más recientes primero.
class PantallaMisRecibos extends ConsumerWidget {
  const PantallaMisRecibos({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) => MarcoPantalla(
    cuerpo: ListView(
      padding: const EdgeInsets.all(16),
      children: [
        Text('Mis recibos', style: Theme.of(context).textTheme.headlineSmall),
        const SizedBox(height: 16),
        ref
            .watch(misRecibosProvider)
            .when(
              loading: () => const Center(child: CircularProgressIndicator()),
              error: (_, _) => ErrorConReintento(
                mensaje: 'No se pudieron cargar tus recibos.',
                alReintentar: () => ref.invalidate(misRecibosProvider),
              ),
              data: (recibos) => recibos.isEmpty
                  ? const Text('Todavía no tienes recibos. Aparecen cuando RRHH cierra una planilla.')
                  : Column(children: [for (final r in recibos) _FilaDeRecibo(recibo: r)]),
            ),
      ],
    ),
  );
}

class _FilaDeRecibo extends StatelessWidget {
  final ReciboPropio recibo;

  const _FilaDeRecibo({required this.recibo});

  @override
  Widget build(BuildContext context) => Card(
    child: Padding(
      padding: const EdgeInsets.all(16),
      child: Wrap(
        spacing: 16,
        runSpacing: 8,
        crossAxisAlignment: WrapCrossAlignment.center,
        alignment: WrapAlignment.spaceBetween,
        children: [
          Text(recibo.planilla.etiqueta, style: Theme.of(context).textTheme.titleMedium),
          Text(dinero(recibo.neto), style: Theme.of(context).textTheme.titleMedium),
          OutlinedButton(
            onPressed: () => showDialog<void>(
              context: context,
              builder: (_) => _DialogoRecibo(recibo: recibo),
            ),
            child: const Text('Ver'),
          ),
        ],
      ),
    ),
  );
}

/// Carga el recibo completo y lo muestra con `VistaRecibo`.
class _DialogoRecibo extends ConsumerStatefulWidget {
  final ReciboPropio recibo;

  const _DialogoRecibo({required this.recibo});

  @override
  ConsumerState<_DialogoRecibo> createState() => _EstadoDialogoRecibo();
}

class _EstadoDialogoRecibo extends ConsumerState<_DialogoRecibo> {
  late Future<ReciboPlanilla> _futuro = ref.read(recibosApiProvider).recibo(widget.recibo.id);

  @override
  Widget build(BuildContext context) => AlertDialog(
    title: Text(widget.recibo.planilla.etiqueta),
    content: SizedBox(
      width: 720,
      child: FutureBuilder<ReciboPlanilla>(
        future: _futuro,
        builder: (context, instantanea) {
          if (instantanea.hasError) {
            return ErrorConReintento(
              mensaje: 'No se pudo cargar el recibo.',
              alReintentar: () => setState(() => _futuro = ref.read(recibosApiProvider).recibo(widget.recibo.id)),
            );
          }
          if (!instantanea.hasData) {
            return const SizedBox(height: 120, child: Center(child: CircularProgressIndicator()));
          }
          return SingleChildScrollView(child: VistaRecibo(recibo: instantanea.data!));
        },
      ),
    ),
    actions: [TextButton(onPressed: () => Navigator.of(context).pop(), child: const Text('Volver'))],
  );
}
