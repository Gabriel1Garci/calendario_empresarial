// Widget de presentación: pestaña "XIII mes" de Planilla. Elegir año y partida, Generar, Recalcular, Cerrar partida y
// Descargar CSV; reutiliza las piezas de la pestaña Quincenas (tarjetas, avisos, tabla) y no tiene bonos.

import 'dart:convert';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../api/cliente_api.dart';
import '../descargas/guardar_archivo.dart';
import '../tema/error_con_reintento.dart';
import '../tema/etiqueta_suave.dart';
import '../tema/tema.dart';
import 'csv_planilla.dart';
import 'detalle_recibo_rrhh.dart';
import 'dialogo_cerrar_planilla.dart';
import 'piezas_planilla.dart';
import 'planilla_actual.dart';
import 'planilla_api.dart';

/// Pestaña XIII mes de la pantalla Planilla.
class PestanaDecimo extends ConsumerWidget {
  const PestanaDecimo({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) => ref
      .watch(decimoActualProvider)
      .when(
        loading: () => const Center(child: CircularProgressIndicator()),
        error: (_, _) => Padding(
          padding: const EdgeInsets.all(16),
          child: ErrorConReintento(
            mensaje: 'No se pudo cargar la planilla.',
            alReintentar: () => ref.read(decimoActualProvider.notifier).recargar(),
          ),
        ),
        data: (datos) => _CuerpoDecimo(datos: datos),
      );
}

class _CuerpoDecimo extends ConsumerStatefulWidget {
  final DatosPlanilla datos;

  const _CuerpoDecimo({required this.datos});

  @override
  ConsumerState<_CuerpoDecimo> createState() => _EstadoCuerpoDecimo();
}

class _EstadoCuerpoDecimo extends ConsumerState<_CuerpoDecimo> {
  final _hoy = DateTime.now();
  late int _anio = _hoy.year;
  int _partida = 1;
  String? _error;
  bool _ocupado = false;

  DecimoActual get _notificador => ref.read(decimoActualProvider.notifier);

  /// Ejecuta una acción de la API; si falla deja su mensaje en pantalla.
  Future<void> _ejecutar(Future<void> Function() accion) async {
    setState(() {
      _ocupado = true;
      _error = null;
    });
    try {
      await accion();
    } on ErrorApi catch (error) {
      if (mounted) setState(() => _error = error.mensaje);
    } on UnsupportedError catch (error) {
      if (mounted) setState(() => _error = error.message);
    } catch (_) {
      if (mounted) setState(() => _error = mensajeSinConexion);
    } finally {
      if (mounted) setState(() => _ocupado = false);
    }
  }

  Future<void> _cerrar(PlanillaDetalle planilla) async {
    final resultado = await showDialog<bool>(
      context: context,
      barrierDismissible: false,
      builder: (_) =>
          DialogoCerrarPlanilla(titulo: '¿Cerrar ${planilla.etiqueta}?', accion: () => _notificador.cerrar()),
    );
    // Si la API rechazó el cierre, la planilla pudo cambiar: se pide de nuevo.
    final sigueAbierta = !(ref.read(decimoActualProvider).value?.abierta?.cerrada ?? true);
    if (resultado == true && sigueAbierta && mounted) await _ejecutar(() => _notificador.recargarAbierta());
  }

  Future<void> _descargarCsv(PlanillaDetalle planilla) => _ejecutar(
    () => ref
        .read(guardarArchivoProvider)
        .guardar(
          'planilla-xiii-${planilla.resumen.inicio}.csv',
          utf8.encode(csvDePlanilla(planilla)),
          'text/csv;charset=utf-8',
        ),
  );

  Widget _selectorDePartida() => Wrap(
    spacing: 12,
    runSpacing: 12,
    crossAxisAlignment: WrapCrossAlignment.center,
    children: [
      SizedBox(
        width: 120,
        child: DropdownButtonFormField<int>(
          isExpanded: true,
          initialValue: _anio,
          decoration: const InputDecoration(labelText: 'Año'),
          items: [
            for (final a in [_hoy.year, _hoy.year - 1]) DropdownMenuItem(value: a, child: Text('$a')),
          ],
          onChanged: (valor) => setState(() => _anio = valor ?? _anio),
        ),
      ),
      SizedBox(
        width: 180,
        child: DropdownButtonFormField<int>(
          isExpanded: true,
          initialValue: _partida,
          decoration: const InputDecoration(labelText: 'Partida'),
          items: [for (var p = 1; p <= 3; p++) DropdownMenuItem(value: p, child: Text('$p.ª partida'))],
          onChanged: (valor) => setState(() => _partida = valor ?? _partida),
        ),
      ),
      FilledButton(
        style: FilledButton.styleFrom(minimumSize: tamanoBotonDialogo),
        onPressed: _ocupado ? null : () => _ejecutar(() => _notificador.generarPartida(_anio, _partida)),
        child: const Text('Generar'),
      ),
    ],
  );

  Widget _estadoYAcciones(PlanillaDetalle planilla) {
    final cerrada = planilla.cerrada;
    return Wrap(
      spacing: 12,
      runSpacing: 12,
      crossAxisAlignment: WrapCrossAlignment.center,
      children: [
        if (widget.datos.lista.length > 1)
          SizedBox(
            width: 280,
            child: DropdownButtonFormField<int>(
              isExpanded: true,
              initialValue: planilla.id,
              decoration: const InputDecoration(labelText: 'Ver planilla'),
              items: [for (final p in widget.datos.lista) DropdownMenuItem(value: p.id, child: Text(p.etiqueta))],
              onChanged: (id) {
                if (id != null && id != planilla.id) _ejecutar(() => _notificador.abrir(id));
              },
            ),
          )
        else
          Text(planilla.etiqueta, style: Theme.of(context).textTheme.titleMedium),
        cerrada
            ? const EtiquetaSuave(texto: 'Cerrada', fondo: colorNeutroSuave, colorTexto: colorNeutroOscuro)
            : const EtiquetaSuave(texto: 'Borrador', fondo: colorAdvertenciaSuave, colorTexto: colorAdvertenciaOscuro),
        if (!cerrada)
          OutlinedButton(
            onPressed: _ocupado ? null : () => _ejecutar(() => _notificador.recalcular()),
            child: const Text('Recalcular'),
          ),
        if (!cerrada)
          FilledButton(
            style: FilledButton.styleFrom(minimumSize: tamanoBotonDialogo),
            onPressed: _ocupado ? null : () => _cerrar(planilla),
            child: const Text('Cerrar partida'),
          ),
        OutlinedButton(onPressed: _ocupado ? null : () => _descargarCsv(planilla), child: const Text('Descargar CSV')),
      ],
    );
  }

  @override
  Widget build(BuildContext context) {
    final planilla = widget.datos.abierta;
    final lineasDeAviso = planilla == null
        ? const <String>[]
        : [
            if (planilla.avisos.quincenasSinCerrar.isNotEmpty)
              'Quincenas sin cerrar: ${planilla.avisos.quincenasSinCerrar.join(', ')}',
            ...lineasDeAvisos(planilla.avisos),
          ];
    return SingleChildScrollView(
      padding: const EdgeInsets.all(16),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          _selectorDePartida(),
          if (_error != null)
            Padding(
              padding: const EdgeInsets.only(top: 12),
              child: Text(_error!, style: const TextStyle(color: colorError)),
            ),
          const SizedBox(height: 16),
          if (planilla == null)
            const Text('Aún no hay partidas. Elige el período y pulsa Generar.')
          else ...[
            _estadoYAcciones(planilla),
            const SizedBox(height: 16),
            TarjetasDeTotales(totales: planilla.totales),
            if (lineasDeAviso.isNotEmpty) ...[const SizedBox(height: 16), AvisoPlanilla(lineas: lineasDeAviso)],
            const SizedBox(height: 16),
            BuscadorYTabla(
              recibos: planilla.recibos,
              alElegir: (r) => abrirDetalleRecibo(context, planilla.id, r.persona),
            ),
          ],
        ],
      ),
    );
  }
}
