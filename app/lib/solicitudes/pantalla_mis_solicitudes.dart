// Widget de presentación: tabla de las solicitudes de la persona con sus acciones (cancelar, ajustar y reenviar).
// Tras cada acción pide la lista de nuevo a la API para mostrar el estado real.

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../api/cliente_api.dart';
import '../navegacion/barra_superior.dart';
import '../tema/tema.dart';
import 'formulario_solicitud.dart';
import 'mis_solicitudes.dart';
import 'solicitudes_api.dart';

/// Pantalla *Mis solicitudes*. `rangoInicialDelFormulario` solo lo usan las pruebas para fijar las fechas sin abrir el calendario.
class PantallaMisSolicitudes extends ConsumerWidget {
  final DateTimeRange? rangoInicialDelFormulario;

  const PantallaMisSolicitudes({super.key, this.rangoInicialDelFormulario});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final solicitudes = ref.watch(misSolicitudesProvider);
    return MarcoPantalla(
      cuerpo: solicitudes.when(
        loading: () => const Center(child: CircularProgressIndicator()),
        error: (_, _) => Center(
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              const Text('No se pudo cargar la lista de solicitudes.'),
              const SizedBox(height: 12),
              TextButton(
                onPressed: () => ref.read(misSolicitudesProvider.notifier).recargar(),
                child: const Text('Reintentar'),
              ),
            ],
          ),
        ),
        data: (lista) => _Contenido(solicitudes: lista, rangoInicial: rangoInicialDelFormulario),
      ),
    );
  }
}

class _Contenido extends ConsumerWidget {
  final List<Solicitud> solicitudes;
  final DateTimeRange? rangoInicial;

  const _Contenido({required this.solicitudes, required this.rangoInicial});

  /// Abre el formulario (nuevo o precargado con una devuelta) y, si envió algo (`true`), recarga la lista.
  Future<void> _abrirFormulario(BuildContext context, WidgetRef ref, {Solicitud? solicitud}) async {
    final envio = await showDialog<bool>(
      context: context,
      builder: (_) =>
          FormularioSolicitud(solicitud: solicitud, fechaInicial: rangoInicial?.start, fechaFinal: rangoInicial?.end),
    );
    if (envio != true) return;
    await ref.read(misSolicitudesProvider.notifier).recargar();
  }

  /// Pide confirmación y cancela; si la API la rechaza muestra su mensaje.
  Future<void> _cancelar(BuildContext context, WidgetRef ref, Solicitud solicitud) async {
    final confirmo = await showDialog<bool>(
      context: context,
      builder: (dialogo) => AlertDialog(
        title: const Text('Cancelar solicitud'),
        content: Text(
          '¿Cancelar la solicitud de ${etiquetasDeTipoSolicitud[solicitud.tipo]} (${solicitud.textoDeFechas})?',
        ),
        actions: [
          TextButton(onPressed: () => Navigator.of(dialogo).pop(false), child: const Text('No')),
          FilledButton(onPressed: () => Navigator.of(dialogo).pop(true), child: const Text('Sí, cancelar')),
        ],
      ),
    );
    if (confirmo != true) return;
    try {
      await ref.read(solicitudesApiProvider).cancelar(solicitud.id);
    } on ErrorApi catch (error) {
      if (context.mounted) ScaffoldMessenger.of(context).showSnackBar(SnackBar(content: Text(error.mensaje)));
    } catch (_) {
      if (context.mounted) {
        ScaffoldMessenger.of(context).showSnackBar(const SnackBar(content: Text(mensajeSinConexion)));
      }
    }
    await ref.read(misSolicitudesProvider.notifier).recargar();
  }

  /// Se puede cancelar mientras está pendiente o devuelta, y una aprobada solo si todavía no empieza.
  bool _sePuedeCancelar(Solicitud solicitud) {
    switch (solicitud.estado) {
      case 'pendiente_supervisor' || 'pendiente_rrhh' || 'devuelta':
        return true;
      case 'aprobada':
        final ahora = DateTime.now();
        return solicitud.fechaInicio.isAfter(DateTime(ahora.year, ahora.month, ahora.day));
      default:
        return false;
    }
  }

  String _textoDeGoce(bool? conGoce) => conGoce == null ? '' : (conGoce ? 'Con goce' : 'Sin goce');

  DataRow _fila(BuildContext context, WidgetRef ref, Solicitud solicitud) {
    return DataRow(
      cells: [
        DataCell(Text(etiquetasDeTipoSolicitud[solicitud.tipo] ?? solicitud.tipo)),
        DataCell(Text(solicitud.textoDeFechas)),
        DataCell(Text(etiquetasDeEstadoSolicitud[solicitud.estado] ?? solicitud.estado)),
        DataCell(Text(_textoDeGoce(solicitud.conGoce))),
        DataCell(Text(solicitud.motivoRechazo ?? solicitud.mensajeDevolucion ?? '')),
        DataCell(
          Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              if (solicitud.estado == 'devuelta') ...[
                OutlinedButton(
                  style: estiloBotonRecuadroEditar(),
                  onPressed: () => _abrirFormulario(context, ref, solicitud: solicitud),
                  child: const Text('Ajustar y reenviar'),
                ),
                const SizedBox(width: 8),
              ],
              if (_sePuedeCancelar(solicitud))
                OutlinedButton(
                  style: estiloBotonRecuadroEditar(),
                  onPressed: () => _cancelar(context, ref, solicitud),
                  child: const Text('Cancelar'),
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
          Row(
            mainAxisAlignment: MainAxisAlignment.spaceBetween,
            children: [
              Text('Mis solicitudes', style: Theme.of(context).textTheme.headlineSmall),
              FilledButton(
                style: FilledButton.styleFrom(minimumSize: tamanoBotonDialogo),
                onPressed: () => _abrirFormulario(context, ref),
                child: const Text('Nueva solicitud'),
              ),
            ],
          ),
          const SizedBox(height: 16),
          Card(
            child: SingleChildScrollView(
              scrollDirection: Axis.horizontal,
              child: DataTable(
                columnSpacing: 28,
                horizontalMargin: 20,
                columns: const [
                  DataColumn(label: Text('Tipo')),
                  DataColumn(label: Text('Fechas')),
                  DataColumn(label: Text('Estado')),
                  DataColumn(label: Text('Goce')),
                  DataColumn(label: Text('Detalle')),
                  DataColumn(label: Text('Acciones')),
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
