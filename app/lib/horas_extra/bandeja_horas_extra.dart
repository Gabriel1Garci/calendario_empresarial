// Widget de presentación + Estado observable: bandeja de horas extra por decidir. El supervisor las aprueba y RRHH
// las confirma (ahí el desglose queda fijo). Tras cada decisión se pide la bandeja de nuevo a la API.

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../auth/sesion.dart';
import '../solicitudes/dialogo_rechazar.dart';
import '../tema/aviso_registro_propio.dart';
import '../tema/bandeja_base.dart';
import '../tema/cuerpo_bandeja.dart';
import '../tema/dialogo_decision.dart';
import '../tema/dialogo_protegido.dart';
import '../tema/tabla_desplazable.dart';
import '../tema/tema.dart';
import '../tema/texto_recortado.dart';
import 'dialogo_desglose.dart';
import 'horas_extra_api.dart';

/// `autoDispose`: al salir de la pantalla la bandeja se descarta, así no sobrevive a un cierre de sesión.
final bandejaHorasExtraProvider = AsyncNotifierProvider.autoDispose<BandejaHorasExtra, List<HorasExtra>>(
  BandejaHorasExtra.new,
  // Sin reintentos automáticos: un error se muestra y la persona decide si reintenta.
  retry: (_, _) => null,
);

class BandejaHorasExtra extends BandejaBase<HorasExtra> {
  /// RRHH ve lo que espera confirmar; el supervisor, lo que espera aprobar.
  @override
  Future<List<HorasExtra>> pedir({required bool esRrhh}) {
    final api = ref.read(horasExtraApiProvider);
    return esRrhh ? api.bandejaRrhh() : api.bandejaSupervisor();
  }
}

/// Contenido de la pestaña *Horas extra* de Aprobaciones.
class BandejaHorasExtraVista extends ConsumerWidget {
  const BandejaHorasExtraVista({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final esRrhh = ref.watch(sesionProvider.select((sesion) => sesion.value?.rol == 'rrhh'));
    return CuerpoBandeja<HorasExtra>(
      estado: ref.watch(bandejaHorasExtraProvider),
      alReintentar: () => ref.read(bandejaHorasExtraProvider.notifier).recargar(),
      construir: (lista) => _Contenido(registros: lista, esRrhh: esRrhh),
    );
  }
}

class _Contenido extends ConsumerWidget {
  final List<HorasExtra> registros;
  final bool esRrhh;

  const _Contenido({required this.registros, required this.esRrhh});

  /// Abre el diálogo y, si decidió algo o hubo un error de la API (`true`), recarga la bandeja.
  Future<void> _abrir(BuildContext context, WidgetRef ref, Widget dialogo) async {
    if (!await abrirDialogoProtegido(context, dialogo)) return;
    await ref.read(bandejaHorasExtraProvider.notifier).recargar();
  }

  List<String> _resumen(HorasExtra registro) => [
    registro.persona.nombre,
    '${registro.departamento.nombre} · ${registro.textoDeHorario}',
    'Total: ${registro.textoDeDuracion}',
  ];

  Widget _aprobar(WidgetRef ref, HorasExtra registro) {
    final api = ref.read(horasExtraApiProvider);
    return esRrhh
        ? DialogoDecision(
            titulo: 'Confirmar horas extra',
            lineas: _resumen(registro),
            efecto: 'Al confirmar, el desglose queda fijo: horas y recargos ya no cambian.',
            textoConfirmar: 'Confirmar',
            accion: () => api.confirmar(registro.id),
          )
        : DialogoDecision(
            titulo: 'Aprobar horas extra',
            lineas: _resumen(registro),
            efecto: 'Pasan a RRHH, que las confirma.',
            textoConfirmar: 'Aprobar',
            accion: () => api.aprobarSupervisor(registro.id),
          );
  }

  Widget _rechazar(WidgetRef ref, HorasExtra registro) => DialogoRechazar(
    titulo: 'Rechazar horas extra',
    lineas: _resumen(registro),
    alRechazar: (motivo) => ref.read(horasExtraApiProvider).rechazar(registro.id, motivo),
  );

  /// Aviso visible en la fila si el desglose trae advertencias del tope; el Tooltip dice la completa.
  Widget _avisoDeTope(HorasExtra registro) {
    final advertencias = registro.desglose?.advertencias ?? const [];
    if (advertencias.isEmpty) return const SizedBox.shrink();
    return Tooltip(
      message: advertencias.join(' '),
      child: const Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          Icon(Icons.warning_amber, size: 18, color: colorAdvertenciaOscuro),
          SizedBox(width: 6),
          Text(
            'Supera el tope',
            style: TextStyle(color: colorAdvertenciaOscuro, fontWeight: FontWeight.w700),
          ),
        ],
      ),
    );
  }

  Widget _verDesglose(BuildContext context, HorasExtra registro) => registro.desglose == null
      ? const SizedBox.shrink()
      : TextButton(
          onPressed: () => showDialog<void>(
            context: context,
            builder: (_) => DialogoDesglose(registro: registro),
          ),
          child: const Text('Ver desglose'),
        );

  DataRow _fila(BuildContext context, WidgetRef ref, HorasExtra registro) {
    final esPropio = registro.persona.id == ref.read(sesionProvider).value?.id;
    return DataRow(
      cells: [
        DataCell(Text(registro.persona.nombre)),
        DataCell(Text(registro.departamento.nombre)),
        DataCell(Text(registro.textoDeHorario)),
        DataCell(Text(registro.textoDeDuracion)),
        DataCell(_avisoDeTope(registro)),
        DataCell(TextoRecortado(texto: registro.comentario ?? '')),
        DataCell(_verDesglose(context, registro)),
        DataCell(
          esPropio
              ? const AvisoRegistroPropio()
              : Row(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    OutlinedButton(
                      style: estiloBotonRecuadroEditar(),
                      onPressed: () => _abrir(context, ref, _aprobar(ref, registro)),
                      child: Text(esRrhh ? 'Confirmar' : 'Aprobar'),
                    ),
                    const SizedBox(width: 8),
                    OutlinedButton(
                      style: estiloBotonRecuadroEditar(),
                      onPressed: () => _abrir(context, ref, _rechazar(ref, registro)),
                      child: const Text('Rechazar'),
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
        Text(
          esRrhh ? 'Horas extra por confirmar' : 'Horas extra por aprobar',
          style: Theme.of(context).textTheme.headlineSmall,
        ),
        const SizedBox(height: 16),
        if (registros.isEmpty)
          const Text('No hay horas extra pendientes.')
        else
          TablaDesplazable(
            columnas: const [
              DataColumn(label: Text('Persona')),
              DataColumn(label: Text('Departamento')),
              DataColumn(label: Text('Fecha y horario')),
              DataColumn(label: Text('Total')),
              DataColumn(label: Text('Aviso')),
              DataColumn(label: Text('Comentario')),
              DataColumn(label: Text('Detalle')),
              DataColumn(label: Text('Acciones')),
            ],
            filas: [for (final registro in registros) _fila(context, ref, registro)],
          ),
      ],
    ),
  );
}
