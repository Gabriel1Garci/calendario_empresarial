// Widget de presentación: las 5 solicitudes más recientes de la persona dentro de Mi portal.
// En pantallas anchas es una tabla (Tipo, Fechas, Duración, Estado); en angostas, una lista.

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../solicitudes/etiqueta_estado.dart';
import '../solicitudes/mis_solicitudes.dart';
import '../solicitudes/solicitudes_api.dart';
import '../tema/tema.dart';
import 'duracion_solicitud.dart';
import 'tarjeta_con_titulo.dart';

/// Cuántas solicitudes se muestran.
const _cantidadVisible = 5;

/// Desde este ancho se muestra la tabla.
const _anchoParaTabla = 700.0;

/// Icono de cada tipo de solicitud.
const _iconosDeTipo = {
  'vacaciones': Icons.beach_access,
  'permiso_dia': Icons.event_busy,
  'permiso_horas': Icons.access_time,
};

String _nombreDeTipo(Solicitud solicitud) => etiquetasDeTipoSolicitud[solicitud.tipo] ?? solicitud.tipo;

class UltimasSolicitudes extends ConsumerWidget {
  const UltimasSolicitudes({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final solicitudes = ref.watch(misSolicitudesProvider);
    return TarjetaConTitulo(
      titulo: 'Últimas solicitudes',
      hijo: solicitudes.when(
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
            : LayoutBuilder(
                builder: (context, restricciones) {
                  final visibles = lista.take(_cantidadVisible).toList();
                  return restricciones.maxWidth >= _anchoParaTabla
                      ? _Tabla(solicitudes: visibles, ancho: restricciones.maxWidth)
                      : _Lista(solicitudes: visibles);
                },
              ),
      ),
    );
  }
}

class _Tabla extends StatelessWidget {
  final List<Solicitud> solicitudes;
  final double ancho;

  const _Tabla({required this.solicitudes, required this.ancho});

  @override
  Widget build(BuildContext context) {
    return SingleChildScrollView(
      scrollDirection: Axis.horizontal,
      child: ConstrainedBox(
        constraints: BoxConstraints(minWidth: ancho),
        child: DataTable(
          headingRowColor: const WidgetStatePropertyAll(colorEncabezadoTabla),
          columns: const [
            DataColumn(label: Text('Tipo')),
            DataColumn(label: Text('Fechas')),
            DataColumn(label: Text('Duración')),
            DataColumn(label: Text('Estado')),
          ],
          rows: [
            for (final solicitud in solicitudes)
              DataRow(
                cells: [
                  DataCell(
                    Row(
                      mainAxisSize: MainAxisSize.min,
                      children: [
                        _IconoDeTipo(tipo: solicitud.tipo),
                        const SizedBox(width: 12),
                        Text(_nombreDeTipo(solicitud)),
                      ],
                    ),
                  ),
                  DataCell(Text(solicitud.textoDeFechas)),
                  DataCell(Text(duracionDeSolicitud(solicitud))),
                  DataCell(EtiquetaEstado(estado: solicitud.estado)),
                ],
              ),
          ],
        ),
      ),
    );
  }
}

class _Lista extends StatelessWidget {
  final List<Solicitud> solicitudes;

  const _Lista({required this.solicitudes});

  @override
  Widget build(BuildContext context) {
    return Column(
      children: [
        for (final solicitud in solicitudes)
          ListTile(
            dense: true,
            contentPadding: EdgeInsets.zero,
            leading: _IconoDeTipo(tipo: solicitud.tipo),
            title: Text('${_nombreDeTipo(solicitud)} · ${solicitud.textoDeFechas}'),
            subtitle: Align(
              alignment: Alignment.centerLeft,
              child: Padding(
                padding: const EdgeInsets.only(top: 4),
                child: EtiquetaEstado(estado: solicitud.estado),
              ),
            ),
          ),
      ],
    );
  }
}

/// Icono del tipo dentro de un recuadro suave.
class _IconoDeTipo extends StatelessWidget {
  final String tipo;

  const _IconoDeTipo({required this.tipo});

  @override
  Widget build(BuildContext context) {
    return Container(
      padding: const EdgeInsets.all(8),
      color: colorTerciarioSuave,
      child: Icon(_iconosDeTipo[tipo] ?? Icons.event_note, size: 20, color: colorPrimario),
    );
  }
}
