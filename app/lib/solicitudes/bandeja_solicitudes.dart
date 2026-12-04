// Widget de presentación: tabla de solicitudes de vacaciones y permisos por decidir (supervisor o RRHH) con sus acciones.
// Tras cada decisión pide la bandeja de nuevo a la API para mostrar el estado real.

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../auth/sesion.dart';
import '../saldo/saldo_api.dart';
import '../tema/aviso_registro_propio.dart';
import '../tema/cuerpo_bandeja.dart';
import '../tema/dialogo_protegido.dart';
import '../tema/tema.dart';
import 'bandeja.dart';
import 'dialogo_aprobar.dart';
import 'dialogo_rechazar.dart';
import 'solicitudes_api.dart';

/// Bandeja del supervisor o aprobación final de RRHH, según el rol de la sesión.
class BandejaSolicitudes extends ConsumerWidget {
  const BandejaSolicitudes({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final esRrhh = ref.watch(sesionProvider.select((sesion) => sesion.value?.rol == 'rrhh'));
    return CuerpoBandeja<Solicitud>(
      estado: ref.watch(bandejaProvider),
      alReintentar: () => ref.read(bandejaProvider.notifier).recargar(),
      construir: (lista) => _Contenido(solicitudes: lista, esRrhh: esRrhh),
    );
  }
}

class _Contenido extends ConsumerWidget {
  final List<Solicitud> solicitudes;
  final bool esRrhh;

  const _Contenido({required this.solicitudes, required this.esRrhh});

  /// Abre el diálogo y, si decidió algo o hubo un conflicto (`true`), recarga la bandeja.
  Future<void> _abrir(BuildContext context, WidgetRef ref, Widget dialogo) async {
    if (!await abrirDialogoProtegido(context, dialogo)) return;
    await ref.read(bandejaProvider.notifier).recargar();
  }

  /// Texto de la advertencia solo en vacaciones; en color de error si el saldo quedaría negativo.
  Widget _celdaSaldo(BuildContext context, AvisoSaldo? aviso) {
    if (aviso == null) return const Text('');
    final colorError = Theme.of(context).colorScheme.error;
    return Text(aviso.texto, style: aviso.negativo ? TextStyle(color: colorError) : null);
  }

  Widget _rechazar(WidgetRef ref, Solicitud solicitud) => DialogoRechazar(
    titulo: 'Rechazar solicitud',
    lineas: [
      '${solicitud.solicitante.nombre} · ${etiquetasDeTipoSolicitud[solicitud.tipo] ?? solicitud.tipo}',
      solicitud.textoDeFechas,
    ],
    alRechazar: (motivo) => ref.read(solicitudesApiProvider).rechazar(solicitud.id, motivo),
  );

  DataRow _fila(BuildContext context, WidgetRef ref, Solicitud solicitud) {
    final esPropia = solicitud.solicitante.id == ref.read(sesionProvider).value?.id;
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
          esPropia
              ? const AvisoRegistroPropio()
              : Row(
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
                      onPressed: () => _abrir(context, ref, _rechazar(ref, solicitud)),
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
