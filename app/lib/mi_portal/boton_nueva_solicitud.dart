// Widget de presentación con una acción: botón verde "Nueva solicitud" (visible cuando el saldo cargó). Abre el formulario ahí mismo y,
// si se envió algo, pide de nuevo el saldo, las últimas solicitudes y el calendario de Mi portal.

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../calendario/calendario_del_equipo.dart';
import '../saldo/mi_saldo.dart';
import '../solicitudes/formulario_solicitud.dart';
import '../solicitudes/mis_solicitudes.dart';
import '../tema/tema.dart';

class BotonNuevaSolicitud extends ConsumerWidget {
  const BotonNuevaSolicitud({super.key});

  Future<void> _abrirFormulario(BuildContext context, WidgetRef ref) async {
    final envio = await showDialog<bool>(context: context, builder: (_) => const FormularioSolicitud());
    if (envio != true) return;
    ref.invalidate(misSolicitudesProvider);
    // Las solicitudes de RRHH nacen aprobadas: ya pueden aparecer en el calendario del equipo.
    ref.invalidate(calendarioDelEquipoProvider);
    await ref.read(miSaldoProvider.notifier).recargar();
  }

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    // Como el resto de Mi portal, solo aparece cuando el saldo ya cargó.
    if (!ref.watch(miSaldoProvider).hasValue) return const SizedBox.shrink();
    return FilledButton.icon(
      style: FilledButton.styleFrom(backgroundColor: colorSecundario, minimumSize: const Size(200, 48)),
      onPressed: () => _abrirFormulario(context, ref),
      icon: const Icon(Icons.add),
      label: const Text('Nueva solicitud'),
    );
  }
}
