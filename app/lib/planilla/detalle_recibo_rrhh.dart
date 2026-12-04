// Widget de presentación: detalle de una persona en la planilla (líneas con su origen, bonos y totales), en un
// diálogo. RRHH agrega, edita y quita bonos mientras la planilla es borrador; en una cerrada solo se lee.
// Cada cambio de bono devuelve el recibo ya recalculado y avisa a la pantalla para que pida de nuevo los totales.

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../api/cliente_api.dart';
import '../recibos/fila_con_registros.dart';
import '../recibos/modelo_recibo.dart';
import '../recibos/vista_recibo.dart';
import '../tema/error_con_reintento.dart';
import '../tema/tema.dart';
import 'dialogo_bono.dart';
import 'planilla_actual.dart';
import 'planilla_api.dart';

const _titulosDeTipo = {'ingreso': 'Ingresos', 'descuento': 'Descuentos', 'deduccion': 'Deducciones de ley'};

/// Abre el detalle de `persona` en la planilla `idPlanilla`.
Future<void> abrirDetalleRecibo(BuildContext context, int idPlanilla, PersonaResumen persona) => showDialog<void>(
  context: context,
  builder: (_) => DetalleReciboRrhh(idPlanilla: idPlanilla, persona: persona),
);

/// Diálogo con el detalle de una persona en la planilla; permite cambiar bonos si es borrador.
class DetalleReciboRrhh extends ConsumerStatefulWidget {
  final int idPlanilla;
  final PersonaResumen persona;

  const DetalleReciboRrhh({super.key, required this.idPlanilla, required this.persona});

  @override
  ConsumerState<DetalleReciboRrhh> createState() => _EstadoDetalleReciboRrhh();
}

class _EstadoDetalleReciboRrhh extends ConsumerState<DetalleReciboRrhh> {
  ReciboPlanilla? _recibo;
  bool _cargando = true;
  bool _fallo = false;
  String? _error;

  PlanillaApi get _api => ref.read(planillaApiProvider);

  @override
  void initState() {
    super.initState();
    _cargar();
  }

  Future<void> _cargar() async {
    setState(() {
      _cargando = true;
      _fallo = false;
    });
    try {
      final recibo = await _api.recibo(widget.idPlanilla, widget.persona.id);
      if (mounted) setState(() => _recibo = recibo);
    } catch (_) {
      if (mounted) setState(() => _fallo = true);
    } finally {
      if (mounted) setState(() => _cargando = false);
    }
  }

  /// Muestra el recibo recalculado y pide de nuevo los totales de la planilla.
  Future<void> _alCambiarBono(ReciboPlanilla recibo) async {
    setState(() {
      _recibo = recibo;
      _error = null;
    });
    try {
      await ref.read(planillaActualProvider.notifier).recargarAbierta();
    } catch (_) {
      if (mounted) setState(() => _error = 'No se pudieron actualizar los totales de la planilla.');
    }
  }

  Future<void> _abrirBono(String titulo, Future<ReciboPlanilla> Function(String, String) guardar, {Bono? bono}) async {
    final resultado = await showDialog<Object?>(
      context: context,
      barrierDismissible: false,
      builder: (_) => DialogoBono(
        titulo: titulo,
        guardar: guardar,
        conceptoInicial: bono?.concepto ?? '',
        montoInicial: bono?.monto ?? '',
      ),
    );
    if (resultado is ReciboPlanilla) await _alCambiarBono(resultado);
  }

  Future<void> _quitar(Bono bono) async {
    try {
      await _alCambiarBono(await _api.quitarBono(widget.idPlanilla, bono.id));
    } on ErrorApi catch (error) {
      if (mounted) setState(() => _error = error.mensaje);
    } catch (_) {
      if (mounted) setState(() => _error = mensajeSinConexion);
    }
  }

  @override
  Widget build(BuildContext context) {
    final recibo = _recibo;
    return AlertDialog(
      title: Text(widget.persona.nombreCompleto),
      content: SizedBox(
        width: 640,
        child: _cargando
            ? const SizedBox(height: 120, child: Center(child: CircularProgressIndicator()))
            : _fallo || recibo == null
            ? ErrorConReintento(mensaje: 'No se pudo cargar el detalle.', alReintentar: _cargar)
            // Cerrada o XIII mes (sin bonos): el recibo completo; el borrador de quincena conserva los bonos.
            : SingleChildScrollView(
                child: recibo.planilla.cerrada || recibo.planilla.tipo == 'decimo'
                    ? VistaRecibo(recibo: recibo)
                    : _contenido(context, recibo),
              ),
      ),
      actions: [TextButton(onPressed: () => Navigator.of(context).pop(), child: const Text('Volver'))],
    );
  }

  Widget _contenido(BuildContext context, ReciboPlanilla recibo) {
    final tema = Theme.of(context);
    final editable = !recibo.planilla.cerrada;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Text(
          [
            'Cédula ${recibo.cedula}',
            recibo.departamento ?? 'Sin departamento',
            if (recibo.salarioMensual != null) 'Salario ${dinero(recibo.salarioMensual!)}',
            'Días pagables ${recibo.diasPagables}',
          ].join(' · '),
          style: tema.textTheme.bodyMedium,
        ),
        for (final aviso in recibo.advertencias)
          Padding(
            padding: const EdgeInsets.only(top: 4),
            child: Text(aviso, style: const TextStyle(color: colorAdvertenciaOscuro)),
          ),
        for (final tipo in _titulosDeTipo.keys) ..._seccion(tema, tipo, recibo),
        const SizedBox(height: 16),
        Text('Bonos', style: tema.textTheme.titleSmall),
        if (recibo.bonos.isEmpty) const Text('Sin bonos en esta planilla.'),
        for (final bono in recibo.bonos) _filaDeBono(recibo, bono, editable),
        if (editable)
          Padding(
            padding: const EdgeInsets.only(top: 8),
            child: Align(
              alignment: Alignment.centerLeft,
              child: FilledButton(
                style: FilledButton.styleFrom(minimumSize: tamanoBotonDialogo),
                onPressed: () => _abrirBono(
                  'Agregar bono',
                  (concepto, monto) => _api.agregarBono(widget.idPlanilla, widget.persona.id, concepto, monto),
                ),
                child: const Text('Agregar bono'),
              ),
            ),
          ),
        if (_error != null)
          Padding(
            padding: const EdgeInsets.only(top: 8),
            child: Text(_error!, style: const TextStyle(color: colorError)),
          ),
        const Divider(height: 24),
        _filaDeTotal('Total ingresos', recibo.totalIngresos),
        _filaDeTotal('Total descuentos', recibo.totalDescuentos),
        _filaDeTotal('Base gravable', recibo.baseGravable),
        _filaDeTotal('Neto a pagar', recibo.neto, destacado: true),
      ],
    );
  }

  List<Widget> _seccion(ThemeData tema, String tipo, ReciboPlanilla recibo) {
    final lineas = [
      for (final l in recibo.lineas)
        if (l.tipo == tipo) l,
    ];
    if (lineas.isEmpty) return const [];
    return [
      const SizedBox(height: 16),
      Text(_titulosDeTipo[tipo]!, style: tema.textTheme.titleSmall),
      for (final linea in lineas) FilaConRegistros(fila: FilaMonto.deLinea(linea)),
    ];
  }

  Widget _filaDeBono(ReciboPlanilla recibo, Bono bono, bool editable) => Padding(
    padding: const EdgeInsets.symmetric(vertical: 4),
    child: Wrap(
      spacing: 12,
      runSpacing: 4,
      crossAxisAlignment: WrapCrossAlignment.center,
      children: [
        Text(bono.concepto),
        Text(dinero(bono.monto)),
        if (editable) ...[
          OutlinedButton(
            style: estiloBotonRecuadroEditar(),
            onPressed: () => _abrirBono(
              'Editar bono',
              (concepto, monto) => _api.editarBono(widget.idPlanilla, bono.id, concepto, monto),
              bono: bono,
            ),
            child: const Text('Editar'),
          ),
          OutlinedButton(
            style: estiloBotonRecuadroPeligro(),
            onPressed: () => _quitar(bono),
            child: const Text('Quitar'),
          ),
        ],
      ],
    ),
  );

  Widget _filaDeTotal(String etiqueta, String monto, {bool destacado = false}) {
    final estilo = destacado ? const TextStyle(fontWeight: FontWeight.w700) : null;
    return Padding(
      padding: const EdgeInsets.symmetric(vertical: 2),
      child: Row(
        children: [
          Expanded(child: Text(etiqueta, style: estilo)),
          Text(dinero(monto), style: estilo),
        ],
      ),
    );
  }
}
