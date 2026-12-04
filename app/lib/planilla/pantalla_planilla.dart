// Widget de presentación: pantalla Planilla (RRHH). Pestañas "Quincenas" y "XIII mes". En Quincenas: selector de
// período con "Generar", el estado y las acciones de la quincena abierta, las tarjetas de totales, los avisos y la
// tabla con buscador; un clic en una fila abre el detalle de la persona.

import 'dart:convert';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../api/cliente_api.dart';
import '../descargas/guardar_archivo.dart';
import '../navegacion/barra_superior.dart';
import '../tema/error_con_reintento.dart';
import '../tema/etiqueta_suave.dart';
import '../tema/tema.dart';
import 'csv_planilla.dart';
import 'detalle_recibo_rrhh.dart';
import 'dialogo_cerrar_planilla.dart';
import 'planilla_actual.dart';
import 'planilla_api.dart';
import 'tabla_planilla.dart';

const _nombresDeMes = [
  'Enero',
  'Febrero',
  'Marzo',
  'Abril',
  'Mayo',
  'Junio',
  'Julio',
  'Agosto',
  'Septiembre',
  'Octubre',
  'Noviembre',
  'Diciembre',
];

/// Desde este ancho las cuatro tarjetas van en una fila; desde `_anchoDosTarjetas`, de dos en dos.
const _anchoCuatroTarjetas = 900.0;
const _anchoDosTarjetas = 500.0;

/// Pantalla Planilla de RRHH, con las pestañas Quincenas y XIII mes.
class PantallaPlanilla extends StatelessWidget {
  const PantallaPlanilla({super.key});

  @override
  Widget build(BuildContext context) => DefaultTabController(
    length: 2,
    child: MarcoPantalla(
      cuerpo: Column(
        children: [
          Padding(
            padding: const EdgeInsets.fromLTRB(16, 16, 16, 0),
            child: Align(
              alignment: Alignment.centerLeft,
              child: Text('Planilla', style: Theme.of(context).textTheme.headlineSmall),
            ),
          ),
          const TabBar(
            tabs: [
              Tab(text: 'Quincenas'),
              Tab(text: 'XIII mes'),
            ],
          ),
          const Expanded(
            // La Tarea 7 reemplaza el texto de la segunda pestaña por la planilla del XIII mes.
            child: TabBarView(
              children: [
                _PestanaQuincenas(),
                Center(child: Text('Próximamente')),
              ],
            ),
          ),
        ],
      ),
    ),
  );
}

class _PestanaQuincenas extends ConsumerWidget {
  const _PestanaQuincenas();

  @override
  Widget build(BuildContext context, WidgetRef ref) => ref
      .watch(planillaActualProvider)
      .when(
        loading: () => const Center(child: CircularProgressIndicator()),
        error: (_, _) => Padding(
          padding: const EdgeInsets.all(16),
          child: ErrorConReintento(
            mensaje: 'No se pudo cargar la planilla.',
            alReintentar: () => ref.read(planillaActualProvider.notifier).recargar(),
          ),
        ),
        data: (datos) => _CuerpoQuincenas(datos: datos),
      );
}

class _CuerpoQuincenas extends ConsumerStatefulWidget {
  final DatosPlanilla datos;

  const _CuerpoQuincenas({required this.datos});

  @override
  ConsumerState<_CuerpoQuincenas> createState() => _EstadoCuerpoQuincenas();
}

class _EstadoCuerpoQuincenas extends ConsumerState<_CuerpoQuincenas> {
  final _busqueda = TextEditingController();
  final _hoy = DateTime.now();
  late int _anio = _hoy.year;
  late int _mes = _hoy.month;
  String _mitad = 'primera';
  String? _error;
  bool _ocupado = false;

  PlanillaActual get _notificador => ref.read(planillaActualProvider.notifier);

  @override
  void dispose() {
    _busqueda.dispose();
    super.dispose();
  }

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
      builder: (_) => DialogoCerrarPlanilla(
        titulo: '¿Cerrar la quincena ${planilla.etiqueta}?',
        accion: () => _notificador.cerrar(),
      ),
    );
    // Si la API rechazó el cierre, la planilla pudo cambiar (por ejemplo, ya estaba cerrada): se pide de nuevo.
    final sigueAbierta = !(ref.read(planillaActualProvider).value?.abierta?.cerrada ?? true);
    if (resultado == true && sigueAbierta && mounted) await _ejecutar(() => _notificador.recargarAbierta());
  }

  Future<void> _descargarCsv(PlanillaDetalle planilla) => _ejecutar(
    () => ref
        .read(guardarArchivoProvider)
        .guardar(
          'planilla-${planilla.resumen.inicio}.csv',
          utf8.encode(csvDePlanilla(planilla)),
          'text/csv;charset=utf-8',
        ),
  );

  Widget _selectorDePeriodo() {
    final anios = [_hoy.year, _hoy.year - 1];
    return Wrap(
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
            items: [for (final a in anios) DropdownMenuItem(value: a, child: Text('$a'))],
            onChanged: (valor) => setState(() => _anio = valor ?? _anio),
          ),
        ),
        SizedBox(
          width: 170,
          child: DropdownButtonFormField<int>(
            isExpanded: true,
            initialValue: _mes,
            decoration: const InputDecoration(labelText: 'Mes'),
            items: [for (var m = 1; m <= 12; m++) DropdownMenuItem(value: m, child: Text(_nombresDeMes[m - 1]))],
            onChanged: (valor) => setState(() => _mes = valor ?? _mes),
          ),
        ),
        SizedBox(
          width: 200,
          child: DropdownButtonFormField<String>(
            isExpanded: true,
            initialValue: _mitad,
            decoration: const InputDecoration(labelText: 'Quincena'),
            items: const [
              DropdownMenuItem(value: 'primera', child: Text('Primera quincena')),
              DropdownMenuItem(value: 'segunda', child: Text('Segunda quincena')),
            ],
            onChanged: (valor) => setState(() => _mitad = valor ?? _mitad),
          ),
        ),
        FilledButton(
          style: FilledButton.styleFrom(minimumSize: tamanoBotonDialogo),
          onPressed: _ocupado ? null : () => _ejecutar(() => _notificador.generar(_anio, _mes, _mitad)),
          child: const Text('Generar'),
        ),
      ],
    );
  }

  Widget _estadoYAcciones(PlanillaDetalle planilla) {
    final cerrada = planilla.cerrada;
    return Wrap(
      spacing: 12,
      runSpacing: 12,
      crossAxisAlignment: WrapCrossAlignment.center,
      children: [
        if (widget.datos.lista.length > 1)
          SizedBox(
            width: 220,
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
            child: const Text('Cerrar quincena'),
          ),
        OutlinedButton(onPressed: _ocupado ? null : () => _descargarCsv(planilla), child: const Text('Descargar CSV')),
      ],
    );
  }

  Widget _tarjetas(TotalesPlanilla totales) => LayoutBuilder(
    builder: (context, restricciones) {
      const separacion = 12.0;
      final ancho = restricciones.maxWidth;
      final porFila = ancho >= _anchoCuatroTarjetas ? 4 : (ancho >= _anchoDosTarjetas ? 2 : 1);
      final anchoTarjeta = (ancho - separacion * (porFila - 1)) / porFila;
      return Wrap(
        spacing: separacion,
        runSpacing: separacion,
        children: [
          _TarjetaTotal(ancho: anchoTarjeta, etiqueta: 'Ingresos', monto: totales.ingresos),
          _TarjetaTotal(ancho: anchoTarjeta, etiqueta: 'Descuentos', monto: totales.descuentos),
          _TarjetaTotal(ancho: anchoTarjeta, etiqueta: 'Deducciones de ley', monto: totales.deducciones),
          _TarjetaTotal(ancho: anchoTarjeta, etiqueta: 'Neto', monto: totales.neto, destacada: true),
        ],
      );
    },
  );

  Widget _avisos(AvisosPlanilla avisos) {
    String nombres(List<PersonaResumen> personas) => personas.map((p) => p.nombreCompleto).join(', ');
    final lineas = [
      if (avisos.sinSalario.isNotEmpty) 'Sin salario: ${nombres(avisos.sinSalario)}',
      if (avisos.sinDepartamento.isNotEmpty) 'Sin departamento: ${nombres(avisos.sinDepartamento)}',
      if (avisos.netoNegativo.isNotEmpty) 'Neto negativo: ${nombres(avisos.netoNegativo)}',
    ];
    return Container(
      width: double.infinity,
      padding: const EdgeInsets.all(12),
      color: colorAdvertenciaSuave,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [for (final linea in lineas) Text(linea, style: const TextStyle(color: colorAdvertenciaOscuro))],
      ),
    );
  }

  /// Filtra por nombre o departamento, sin distinguir mayúsculas.
  List<ReciboResumen> _filtrar(List<ReciboResumen> recibos) {
    final texto = _busqueda.text.trim().toLowerCase();
    if (texto.isEmpty) return recibos;
    return [
      for (final r in recibos)
        if (r.persona.nombreCompleto.toLowerCase().contains(texto) ||
            (r.departamento ?? '').toLowerCase().contains(texto))
          r,
    ];
  }

  @override
  Widget build(BuildContext context) {
    final planilla = widget.datos.abierta;
    final filtrados = planilla == null ? const <ReciboResumen>[] : _filtrar(planilla.recibos);
    return SingleChildScrollView(
      padding: const EdgeInsets.all(16),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          _selectorDePeriodo(),
          if (_error != null)
            Padding(
              padding: const EdgeInsets.only(top: 12),
              child: Text(_error!, style: const TextStyle(color: colorError)),
            ),
          const SizedBox(height: 16),
          if (planilla == null)
            const Text('Aún no hay quincenas. Elige el período y pulsa Generar.')
          else ...[
            _estadoYAcciones(planilla),
            const SizedBox(height: 16),
            _tarjetas(planilla.totales),
            if (planilla.avisos.hayAvisos) ...[const SizedBox(height: 16), _avisos(planilla.avisos)],
            const SizedBox(height: 16),
            Card(
              child: Padding(
                padding: const EdgeInsets.all(12),
                // `container: true`: sin su propio nodo de accesibilidad la tarjeta se fusiona con el campo.
                child: Semantics(
                  container: true,
                  child: TextField(
                    controller: _busqueda,
                    onChanged: (_) => setState(() {}),
                    decoration: const InputDecoration(
                      labelText: 'Buscar por nombre o departamento',
                      prefixIcon: Icon(Icons.search),
                    ),
                  ),
                ),
              ),
            ),
            const SizedBox(height: 12),
            if (filtrados.isEmpty)
              const Text('Nadie coincide con la búsqueda.')
            else
              TablaPlanilla(recibos: filtrados, alElegir: (r) => abrirDetalleRecibo(context, planilla.id, r.persona)),
          ],
        ],
      ),
    );
  }
}

/// Una tarjeta de total; la de Neto va destacada en azul marino.
class _TarjetaTotal extends StatelessWidget {
  final double ancho;
  final String etiqueta;
  final String monto;
  final bool destacada;

  const _TarjetaTotal({required this.ancho, required this.etiqueta, required this.monto, this.destacada = false});

  @override
  Widget build(BuildContext context) {
    final tema = Theme.of(context).textTheme;
    final color = destacada ? colorTextoSobrePrimario : null;
    return SizedBox(
      width: ancho,
      child: Card(
        color: destacada ? colorPrimario : null,
        child: Padding(
          padding: const EdgeInsets.all(16),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Text(etiqueta, style: tema.labelLarge?.copyWith(color: color)),
              const SizedBox(height: 4),
              Text(
                dinero(monto),
                style: tema.titleLarge?.copyWith(color: color, fontWeight: FontWeight.w700),
              ),
            ],
          ),
        ),
      ),
    );
  }
}
