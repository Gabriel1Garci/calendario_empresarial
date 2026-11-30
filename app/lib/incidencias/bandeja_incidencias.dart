// Widget de presentación + Estado observable: bandeja de ausencias y tardanzas que RRHH debe marcar como
// justificadas o injustificadas. Cada decisión pide confirmación y dice su efecto en la planilla.

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../auth/sesion.dart';
import '../tema/aviso_registro_propio.dart';
import '../tema/bandeja_base.dart';
import '../tema/cuerpo_bandeja.dart';
import '../tema/dialogo_decision.dart';
import '../tema/dialogo_protegido.dart';
import '../tema/tabla_desplazable.dart';
import '../tema/tema.dart';
import '../tema/texto_recortado.dart';
import 'incidencias_api.dart';

/// `autoDispose`: al salir de la pantalla la bandeja se descarta, así no sobrevive a un cierre de sesión.
final bandejaIncidenciasProvider = AsyncNotifierProvider.autoDispose<BandejaIncidencias, List<Incidencia>>(
  BandejaIncidencias.new,
  // Sin reintentos automáticos: un error se muestra y la persona decide si reintenta.
  retry: (_, _) => null,
);

class BandejaIncidencias extends BandejaBase<Incidencia> {
  /// Solo RRHH decide; la pestaña no existe para otros roles.
  @override
  Future<List<Incidencia>> pedir({required bool esRrhh}) => ref.read(incidenciasApiProvider).pendientes();
}

/// Contenido de la pestaña *Ausencias y tardanzas* de Aprobaciones (solo RRHH).
class BandejaIncidenciasVista extends ConsumerWidget {
  const BandejaIncidenciasVista({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) => CuerpoBandeja<Incidencia>(
    estado: ref.watch(bandejaIncidenciasProvider),
    alReintentar: () => ref.read(bandejaIncidenciasProvider.notifier).recargar(),
    construir: (lista) => _Contenido(incidencias: lista),
  );
}

class _Contenido extends ConsumerWidget {
  final List<Incidencia> incidencias;

  const _Contenido({required this.incidencias});

  Future<void> _decidir(BuildContext context, WidgetRef ref, Incidencia incidencia, {required bool justificada}) async {
    final tipo = etiquetasDeTipoIncidencia[incidencia.tipo] ?? incidencia.tipo;
    final recargar = await abrirDialogoProtegido(
      context,
      DialogoDecision(
        titulo: justificada ? 'Marcar como justificada' : 'Marcar como injustificada',
        lineas: [
          '${incidencia.persona.nombre} · $tipo',
          '${incidencia.textoDeFechas} · ${incidencia.textoDeDuracion}',
          if (incidencia.motivo != null) 'Motivo: ${incidencia.motivo}',
        ],
        efecto: justificada
            ? 'Justificada: no se descuenta en la planilla.'
            : 'Injustificada: se descuenta en la planilla.',
        textoConfirmar: justificada ? 'Justificada' : 'Injustificada',
        accion: () =>
            ref.read(incidenciasApiProvider).decidir(incidencia.id, justificada ? 'justificada' : 'injustificada'),
      ),
    );
    if (recargar) await ref.read(bandejaIncidenciasProvider.notifier).recargar();
  }

  Widget _motivoYComentario(BuildContext context, Incidencia incidencia) {
    final comentario = incidencia.comentario;
    return Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        TextoRecortado(texto: incidencia.motivo ?? ''),
        if (comentario != null && comentario.isNotEmpty)
          TextoRecortado(texto: comentario, estilo: Theme.of(context).textTheme.bodySmall),
      ],
    );
  }

  DataRow _fila(BuildContext context, WidgetRef ref, Incidencia incidencia) {
    final esPropia = incidencia.persona.id == ref.read(sesionProvider).value?.id;
    return DataRow(
      cells: [
        DataCell(Text(incidencia.persona.nombre)),
        DataCell(Text(incidencia.departamento.nombre)),
        DataCell(Text(etiquetasDeTipoIncidencia[incidencia.tipo] ?? incidencia.tipo)),
        DataCell(Text(incidencia.textoDeFechas)),
        DataCell(Text(incidencia.textoDeDuracion)),
        DataCell(_motivoYComentario(context, incidencia)),
        DataCell(
          esPropia
              ? const AvisoRegistroPropio()
              : Row(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    OutlinedButton(
                      style: estiloBotonRecuadroEditar(),
                      onPressed: () => _decidir(context, ref, incidencia, justificada: true),
                      child: const Text('Justificada'),
                    ),
                    const SizedBox(width: 8),
                    OutlinedButton(
                      style: estiloBotonRecuadroEditar(),
                      onPressed: () => _decidir(context, ref, incidencia, justificada: false),
                      child: const Text('Injustificada'),
                    ),
                  ],
                ),
        ),
      ],
    );
  }

  @override
  Widget build(BuildContext context, WidgetRef ref) => SingleChildScrollView(
    padding: const EdgeInsets.all(16),
    child: Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Text('Ausencias y tardanzas por validar', style: Theme.of(context).textTheme.headlineSmall),
        const SizedBox(height: 16),
        if (incidencias.isEmpty)
          const Text('No hay ausencias ni tardanzas pendientes.')
        else
          TablaDesplazable(
            columnas: const [
              DataColumn(label: Text('Persona')),
              DataColumn(label: Text('Departamento')),
              DataColumn(label: Text('Tipo')),
              DataColumn(label: Text('Fechas')),
              DataColumn(label: Text('Duración')),
              DataColumn(label: Text('Motivo')),
              DataColumn(label: Text('Acciones')),
            ],
            filas: [for (final incidencia in incidencias) _fila(context, ref, incidencia)],
          ),
      ],
    ),
  );
}
