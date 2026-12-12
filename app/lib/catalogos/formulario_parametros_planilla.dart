// Patrón Formulario controlado: parámetros de la planilla (CSS, seguro educativo, tabla del ISR, XIII mes y empresa).
// Los porcentajes se muestran y se piden como porcentaje (9.75) y se envían como fracción ("0.0975"), convertidos
// sobre el texto (ver `porcentajes.dart`). Los días por mes y por quincena no se muestran: se reenvían como llegaron.

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../api/cliente_api.dart';
import '../empresa/nombre_empresa.dart';
import '../planilla/planilla_api.dart';
import '../tema/tema.dart';
import 'porcentajes.dart';

const _mensajeNumeroInvalido = 'Escribe un número válido.';

final _numeroSinSigno = RegExp(r'^\d+([.,]\d+)?$');

/// Un tramo de la tabla del ISR en pantalla: un controlador por columna.
class _FilaIsr {
  final TextEditingController desde;
  final TextEditingController hasta;
  final TextEditingController base;
  final TextEditingController porcentaje;

  _FilaIsr(TramoIsr tramo)
    : desde = TextEditingController(text: tramo.desde),
      hasta = TextEditingController(text: tramo.hasta ?? ''),
      base = TextEditingController(text: tramo.base),
      porcentaje = TextEditingController(text: fraccionAPorcentaje(tramo.porcentaje) ?? tramo.porcentaje);

  void liberar() {
    desde.dispose();
    hasta.dispose();
    base.dispose();
    porcentaje.dispose();
  }
}

/// Formulario de los parámetros de planilla; guarda con la API de planilla.
class FormularioParametrosPlanilla extends ConsumerStatefulWidget {
  /// Valores actuales, tal como los devolvió la API.
  final ConfiguracionPlanilla valores;

  const FormularioParametrosPlanilla({super.key, required this.valores});

  @override
  ConsumerState<FormularioParametrosPlanilla> createState() => _EstadoFormularioParametrosPlanilla();
}

class _EstadoFormularioParametrosPlanilla extends ConsumerState<FormularioParametrosPlanilla> {
  final _formulario = GlobalKey<FormState>();

  static String _enPorcentaje(String fraccion) => fraccionAPorcentaje(fraccion) ?? fraccion;

  late final _css = TextEditingController(text: _enPorcentaje(widget.valores.porcentajeCss));
  late final _seguroEducativo = TextEditingController(text: _enPorcentaje(widget.valores.porcentajeSeguroEducativo));
  late final _mesesIsr = TextEditingController(text: widget.valores.mesesProyeccionIsr);
  late final _quincenasPorAnio = TextEditingController(text: widget.valores.quincenasPorAnio);
  late final _cssDecimo = TextEditingController(text: _enPorcentaje(widget.valores.porcentajeCssDecimo));
  late final _seguroEducativoDecimo = TextEditingController(
    text: _enPorcentaje(widget.valores.porcentajeSeguroEducativoDecimo),
  );
  late final _isrDecimo = TextEditingController(text: _enPorcentaje(widget.valores.porcentajeIsrDecimo));
  late final _empresaNombre = TextEditingController(text: widget.valores.empresaNombre);
  late final _empresaRuc = TextEditingController(text: widget.valores.empresaRuc);
  late final List<_FilaIsr> _tramos = [for (final t in widget.valores.tablaIsr) _FilaIsr(t)];

  String? _error;
  String? _aviso;
  bool _enviando = false;

  @override
  void dispose() {
    for (final c in [
      _css,
      _seguroEducativo,
      _mesesIsr,
      _quincenasPorAnio,
      _cssDecimo,
      _seguroEducativoDecimo,
      _isrDecimo,
      _empresaNombre,
      _empresaRuc,
    ]) {
      c.dispose();
    }
    for (final t in _tramos) {
      t.liberar();
    }
    super.dispose();
  }

  String? _validarPorcentaje(String? texto) => porcentajeAFraccion(texto ?? '') == null ? _mensajeNumeroInvalido : null;

  String? _validarNumero(String? texto) =>
      _numeroSinSigno.hasMatch((texto ?? '').trim()) ? null : _mensajeNumeroInvalido;

  String? _validarNumeroOpcional(String? texto) => (texto ?? '').trim().isEmpty ? null : _validarNumero(texto);

  String _numero(TextEditingController c) => c.text.trim().replaceAll(',', '.');

  String _fraccion(TextEditingController c) => porcentajeAFraccion(c.text)!;

  ConfiguracionPlanilla _armar() => ConfiguracionPlanilla(
    diasPorMes: widget.valores.diasPorMes,
    diasPorQuincena: widget.valores.diasPorQuincena,
    porcentajeCss: _fraccion(_css),
    porcentajeSeguroEducativo: _fraccion(_seguroEducativo),
    mesesProyeccionIsr: _numero(_mesesIsr),
    quincenasPorAnio: _numero(_quincenasPorAnio),
    tablaIsr: [
      for (final t in _tramos)
        TramoIsr(
          desde: _numero(t.desde),
          hasta: t.hasta.text.trim().isEmpty ? null : _numero(t.hasta),
          base: _numero(t.base),
          porcentaje: _fraccion(t.porcentaje),
        ),
    ],
    porcentajeCssDecimo: _fraccion(_cssDecimo),
    porcentajeSeguroEducativoDecimo: _fraccion(_seguroEducativoDecimo),
    porcentajeIsrDecimo: _fraccion(_isrDecimo),
    empresaNombre: _empresaNombre.text.trim(),
    empresaRuc: _empresaRuc.text.trim(),
  );

  Future<void> _guardar() async {
    setState(() {
      _error = null;
      _aviso = null;
    });
    if (!_formulario.currentState!.validate()) return;
    setState(() => _enviando = true);
    try {
      await ref.read(planillaApiProvider).guardarParametros(_armar());
      // La barra, el login y la pestaña muestran `empresa_nombre`: se vuelve a pedir sin recargar la página.
      ref.invalidate(nombreEmpresaProvider);
      if (mounted) setState(() => _aviso = 'Parámetros guardados.');
    } on ErrorApi catch (error) {
      if (mounted) setState(() => _error = error.mensaje);
    } catch (_) {
      if (mounted) setState(() => _error = mensajeSinConexion);
    } finally {
      if (mounted) setState(() => _enviando = false);
    }
  }

  Widget _campo(
    TextEditingController controlador,
    String etiqueta, {
    String? Function(String?)? validador,
    String? ayuda,
    bool numerico = true,
  }) => Padding(
    padding: const EdgeInsets.only(bottom: 12),
    child: TextFormField(
      controller: controlador,
      validator: validador,
      keyboardType: numerico ? const TextInputType.numberWithOptions(decimal: true) : null,
      decoration: InputDecoration(labelText: etiqueta, helperText: ayuda),
    ),
  );

  Widget _titulo(String texto) => Padding(
    padding: const EdgeInsets.only(top: 12, bottom: 12),
    child: Text(texto, style: Theme.of(context).textTheme.titleMedium),
  );

  Widget _filaDeTramo(int indice) {
    final t = _tramos[indice];
    Widget campo(TextEditingController c, String etiqueta, String? Function(String?) validador, {String? pista}) =>
        SizedBox(
          width: 150,
          child: TextFormField(
            controller: c,
            validator: validador,
            keyboardType: const TextInputType.numberWithOptions(decimal: true),
            decoration: InputDecoration(labelText: etiqueta, hintText: pista),
          ),
        );
    return Padding(
      padding: const EdgeInsets.only(bottom: 12),
      child: Wrap(
        spacing: 12,
        runSpacing: 12,
        crossAxisAlignment: WrapCrossAlignment.center,
        children: [
          campo(t.desde, 'Desde', _validarNumero),
          campo(t.hasta, 'Hasta', _validarNumeroOpcional, pista: 'Sin límite'),
          campo(t.base, 'Base', _validarNumero),
          campo(t.porcentaje, 'Porcentaje %', _validarPorcentaje),
          if (_tramos.length > 1)
            IconButton(
              tooltip: 'Quitar tramo',
              icon: const Icon(Icons.delete_outline),
              onPressed: () => setState(() => _tramos.removeAt(indice).liberar()),
            ),
        ],
      ),
    );
  }

  @override
  Widget build(BuildContext context) => Align(
    alignment: Alignment.topLeft,
    child: ConstrainedBox(
      constraints: const BoxConstraints(maxWidth: 640),
      child: Form(
        key: _formulario,
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            _titulo('Quincena'),
            _campo(_css, 'Seguro social (CSS) %', validador: _validarPorcentaje, ayuda: '9.75 = 9.75 %'),
            _campo(_seguroEducativo, 'Seguro educativo %', validador: _validarPorcentaje),
            _campo(_mesesIsr, 'Meses de proyección del ISR', validador: _validarNumero),
            _campo(_quincenasPorAnio, 'Quincenas por año', validador: _validarNumero),
            _titulo('Tabla del ISR (anual)'),
            for (var i = 0; i < _tramos.length; i++) _filaDeTramo(i),
            Align(
              alignment: Alignment.centerLeft,
              child: TextButton(
                onPressed: () => setState(
                  () => _tramos.add(_FilaIsr(const TramoIsr(desde: '0', hasta: null, base: '0', porcentaje: '0'))),
                ),
                child: const Text('Agregar tramo'),
              ),
            ),
            _titulo('XIII mes'),
            _campo(_cssDecimo, 'Seguro social del XIII mes %', validador: _validarPorcentaje),
            _campo(_seguroEducativoDecimo, 'Seguro educativo del XIII mes %', validador: _validarPorcentaje),
            _campo(_isrDecimo, 'ISR del XIII mes %', validador: _validarPorcentaje),
            _titulo('Empresa'),
            _campo(_empresaNombre, 'Nombre de la empresa', numerico: false),
            _campo(_empresaRuc, 'RUC', numerico: false),
            if (_error != null) Text(_error!, style: TextStyle(color: Theme.of(context).colorScheme.error)),
            if (_aviso != null) Text(_aviso!),
            const SizedBox(height: 12),
            FilledButton(
              style: FilledButton.styleFrom(minimumSize: tamanoBotonDialogo),
              onPressed: _enviando ? null : _guardar,
              child: const Text('Guardar parámetros'),
            ),
          ],
        ),
      ),
    ),
  );
}
