// Widget de presentación: "Mi portal", la parte de Inicio para quien solicita días. Muestra el saldo de vacaciones,
// las acciones rápidas, las últimas solicitudes y los ajustes de RRHH. Pide los datos solo cuando se muestra.

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

import '../saldo/lista_ajustes.dart';
import '../saldo/mi_saldo.dart';
import '../saldo/saldo_api.dart';
import '../solicitudes/formulario_solicitud.dart';
import '../solicitudes/mis_solicitudes.dart';
import '../tema/tema.dart';
import '../usuarios/roles.dart';
import 'tarjetas_saldo.dart';
import 'ultimas_solicitudes.dart';

const _notaSinFechaDeIngreso = 'Recursos Humanos aún no registra tu fecha de ingreso: todavía no acumulas días.';

class MiPortal extends ConsumerWidget {
  /// Rol de la sesión: decide si se muestra el acceso a Aprobaciones.
  final String rol;

  const MiPortal({super.key, required this.rol});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final saldo = ref.watch(miSaldoProvider);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Text('Mi portal', style: Theme.of(context).textTheme.titleLarge),
        const SizedBox(height: 12),
        saldo.when(
          loading: () => const Center(child: Padding(padding: EdgeInsets.all(24), child: CircularProgressIndicator())),
          error: (_, _) => Row(
            children: [
              const Flexible(child: Text('No se pudo cargar tu saldo.')),
              TextButton(onPressed: () => ref.read(miSaldoProvider.notifier).recargar(), child: const Text('Reintentar')),
            ],
          ),
          data: (detalle) => _ContenidoSaldo(detalle: detalle, rol: rol),
        ),
        const SizedBox(height: 24),
        const UltimasSolicitudes(),
      ],
    );
  }
}

class _ContenidoSaldo extends ConsumerWidget {
  final DetalleSaldo detalle;
  final String rol;

  const _ContenidoSaldo({required this.detalle, required this.rol});

  /// Abre el formulario ahí mismo; si se envió algo, el saldo y las últimas solicitudes se piden de nuevo.
  Future<void> _nuevaSolicitud(BuildContext context, WidgetRef ref) async {
    final envio = await showDialog<bool>(context: context, builder: (_) => const FormularioSolicitud());
    if (envio != true) return;
    ref.invalidate(misSolicitudesProvider);
    await ref.read(miSaldoProvider.notifier).recargar();
  }

  /// Nota bajo las tarjetas: falta la fecha de ingreso, o cuánto suman los ajustes de RRHH.
  String? get _nota {
    if (detalle.fechaIngreso == null) return _notaSinFechaDeIngreso;
    if (detalle.saldo.hayAjustes) return 'Incluye ajustes de RRHH: ${diasConSigno(detalle.saldo.ajustes)} días.';
    return null;
  }

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final nota = _nota;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        TarjetasSaldo(saldo: detalle.saldo),
        if (nota != null) Padding(padding: const EdgeInsets.only(top: 12), child: Text(nota)),
        const SizedBox(height: 16),
        Wrap(
          spacing: 12,
          runSpacing: 8,
          children: [
            FilledButton(
              style: FilledButton.styleFrom(minimumSize: tamanoBotonDialogo),
              onPressed: () => _nuevaSolicitud(context, ref),
              child: const Text('Nueva solicitud'),
            ),
            OutlinedButton(
              style: OutlinedButton.styleFrom(minimumSize: tamanoBotonDialogo),
              onPressed: () => context.go('/solicitudes'),
              child: const Text('Mis solicitudes'),
            ),
            if (rolesQueAprueban.contains(rol))
              OutlinedButton(
                style: OutlinedButton.styleFrom(minimumSize: tamanoBotonDialogo),
                onPressed: () => context.go('/aprobaciones'),
                child: const Text('Aprobaciones'),
              ),
          ],
        ),
        if (detalle.ajustes.isNotEmpty) ...[
          const SizedBox(height: 24),
          _Ajustes(ajustes: detalle.ajustes),
        ],
      ],
    );
  }
}

/// Historial de ajustes de RRHH (el más reciente primero, como lo envía la API).
class _Ajustes extends StatelessWidget {
  final List<AjusteSaldo> ajustes;

  const _Ajustes({required this.ajustes});

  @override
  Widget build(BuildContext context) {
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Text('Ajustes de saldo', style: Theme.of(context).textTheme.titleMedium),
        const SizedBox(height: 8),
        Card(margin: EdgeInsets.zero, child: ListaAjustes(ajustes: ajustes)),
      ],
    );
  }
}
