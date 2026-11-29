// Widget de presentación: tabla de solicitudes por decidir (supervisor o RRHH) con sus acciones.
// Tras cada decisión pide la bandeja de nuevo a la API para mostrar el estado real.

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../auth/sesion.dart';
import '../navegacion/barra_superior.dart';
import '../saldo/saldo_api.dart';
import '../tema/tema.dart';
import 'bandeja.dart';
import 'dialogo_aprobar.dart';
import 'dialogo_rechazar.dart';
import 'solicitudes_api.dart';

/// Pantalla *Aprobaciones*: bandeja del supervisor o aprobación final de RRHH, según el rol de la sesión.
class PantallaAprobaciones extends ConsumerWidget {
  const PantallaAprobaciones({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final bandeja = ref.watch(bandejaProvider);
    final esRrhh = ref.watch(sesionProvider.select((sesion) => sesion.value?.rol == 'rrhh'));
    return MarcoPantalla(
      cuerpo: bandeja.when(
        loading: () => const Center(child: CircularProgressIndicator()),
        error: (_, _) => Center(
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              const Text('No se pudo cargar la bandeja.'),
              const SizedBox(height: 12),
              TextButton(
                onPressed: () => ref.read(bandejaProvider.notifier).recargar(),
                child: const Text('Reintentar'),
              ),
            ],
          ),
        ),
        data: (lista) => _Contenido(solicitudes: lista, esRrhh: esRrhh),
      ),
    );
  }
}

class _Contenido extends ConsumerWidget {
  final List<Solicitud> solicitudes;
  final bool esRrhh;

  const _Contenido({required this.solicitudes, required this.esRrhh});

  /// Abre el diálogo y, si decidió algo o hubo un conflicto (`true`), recarga la bandeja.
  Future<void> _abrir(BuildContext context, WidgetRef ref, Widget dialogo) async {
    final recargar = await showDialog<bool>(context: context, builder: (_) => dialogo);
    if (recargar != true) return;
    await ref.read(bandejaProvider.notifier).recargar();
  }

  /// Texto de la advertencia solo en vacaciones; en color de error si el saldo quedaría negativo.
  Widget _celdaSaldo(BuildContext context, AvisoSaldo? aviso) {
    if (aviso == null) return const Text('');
    final colorError = Theme.of(context).colorScheme.error;
    return Text(aviso.texto, style: aviso.negativo ? TextStyle(color: colorError) : null);
  }

  DataRow _fila(BuildContext context, WidgetRef ref, Solicitud solicitud) {
    return DataRow(
      cells: [
        if (esRrhh) DataCell(Text('${solicitud.ordenDeLlegada ?? ''}')),
        DataCell(Text(solicitud.solicitante.nombre)),
        DataCell(Text(solicitud.departamento.nombre)),
        DataCell(Text(etiquetasDeTipoSolicitud[solicitud.tipo] ?? solicitud.tipo)),
        DataCell(Text(solicitud.textoDeFechas)),
        DataCell(Text(solicitud.textoDeEnvio)),
        if (esRrhh) DataCell(Text(solicitud.avisoTotal?.texto ?? '')),
        DataCell(_celdaSaldo(context, solicitud.avisoSaldo)),
        DataCell(
          Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              OutlinedButton(
                style: estiloBotonRecuadroEditar(),
                onPressed: () => _abrir(context, ref, DialogoAprobar(solicitud: solicitud, esRrhh: esRrhh)),
                child: const Text('Aprobar'),
              ),
              const SizedBox(width: 8),
              OutlinedButton(
                style: estiloBotonRecuadroEditar(),
                onPressed: () => _abrir(context, ref, DialogoRechazar(solicitud: solicitud)),
                child: const Text('Rechazar'),
              ),
            ],
          ),
        ),
      ],
    );
  }

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    return SingleChildScrollView(
      padding: const EdgeInsets.all(16),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Text(
            esRrhh ? 'Aprobación final de RRHH' : 'Bandeja del supervisor',
            style: Theme.of(context).textTheme.headlineSmall,
          ),
          const SizedBox(height: 16),
          if (solicitudes.isEmpty)
            const Text('No hay solicitudes pendientes.')
          else
            Card(
              child: SingleChildScrollView(
                scrollDirection: Axis.horizontal,
                child: DataTable(
                  columnSpacing: 28,
                  horizontalMargin: 20,
                  columns: [
                    if (esRrhh) const DataColumn(label: Text('Orden')),
                    const DataColumn(label: Text('Persona')),
                    const DataColumn(label: Text('Departamento')),
                    const DataColumn(label: Text('Tipo')),
                    const DataColumn(label: Text('Fechas')),
                    const DataColumn(label: Text('Enviada')),
                    if (esRrhh) const DataColumn(label: Text('Total fuera')),
                    const DataColumn(label: Text('Saldo')),
                    const DataColumn(label: Text('Acciones')),
                  ],
                  rows: [for (final solicitud in solicitudes) _fila(context, ref, solicitud)],
                ),
              ),
            ),
        ],
      ),
    );
  }
}
