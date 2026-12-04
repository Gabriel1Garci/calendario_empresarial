// Patrón Formulario controlado: tarjeta para registrar una ausencia o una tardanza. RRHH ve además "Registrar para"
// y "Decisión". Al registrar limpia el campo y recarga el historial; si la API rechaza, conserva lo escrito.

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../api/cliente_api.dart';
import '../catalogos/catalogos_api.dart';
import '../empleados/empleados_api.dart';
import '../feriados/feriados_api.dart';
import '../tema/tema.dart';
import 'incidencias_api.dart';
import 'mis_incidencias.dart';
import '../tema/campo_aislado.dart';
import '../tema/campos_separados.dart';
import 'selector_empleado.dart';
import 'selector_motivo.dart';

/// Días hacia atrás que se pueden registrar (el mismo plazo que acepta la API).
const _diasHaciaAtras = 60;

/// Máximo de caracteres del texto de "Otro" y del comentario.
const _largoMaximoTexto = 300;

final _formatoDeHora = RegExp(r'^([01]\d|2[0-3]):[0-5]\d$');

class FormularioIncidencia extends ConsumerStatefulWidget {
  /// Día de hoy; las pruebas lo fijan, en la app es `DateTime.now()`.
  final DateTime hoy;

  /// RRHH elige para quién registra y con qué decisión.
  final bool esRrhh;

  const FormularioIncidencia({super.key, required this.hoy, required this.esRrhh});

  @override
  ConsumerState<FormularioIncidencia> createState() => _EstadoFormularioIncidencia();
}

class _EstadoFormularioIncidencia extends ConsumerState<FormularioIncidencia> {
  final _clave = GlobalKey<FormState>();
  final _textoInicio = TextEditingController();
  final _textoFin = TextEditingController();
  final _hora = TextEditingController();
  final _otro = TextEditingController();
  final _comentario = TextEditingController();
  String _tipo = 'ausencia';
  DateTime? _inicio;
  DateTime? _fin;

  /// Mientras la fecha final no se toca, acompaña a la inicial.
  bool _finElegida = false;
  int? _motivoId;
  bool _paraOtro = false;
  Empleado? _empleado;
  bool _empleadoFaltante = false;
  String? _decision;

  /// Cambia al limpiar: con una clave nueva los campos del formulario se vuelven a crear vacíos.
  int _version = 0;
  String? _error;
  String? _exito;
  bool _enviando = false;

  late final DateTime _hoy = DateTime(widget.hoy.year, widget.hoy.month, widget.hoy.day);
  late final DateTime _primerDia = DateTime(_hoy.year, _hoy.month, _hoy.day - _diasHaciaAtras);

  bool get _esAusencia => _tipo == 'ausencia';

  @override
  void dispose() {
    for (final controlador in [_textoInicio, _textoFin, _hora, _otro, _comentario]) {
      controlador.dispose();
    }
    super.dispose();
  }

  void _escribirFechas() {
    _textoInicio.text = _inicio == null ? '' : fechaParaPersonas(_inicio!);
    _textoFin.text = _fin == null ? '' : fechaParaPersonas(_fin!);
  }

  Future<DateTime?> _elegirDia({required DateTime primero, DateTime? actual}) {
    final dentro = actual != null && !actual.isBefore(primero) && !actual.isAfter(_hoy);
    return showDatePicker(context: context, initialDate: dentro ? actual : _hoy, firstDate: primero, lastDate: _hoy);
  }

  Future<void> _elegirInicio() async {
    final elegida = await _elegirDia(primero: _primerDia, actual: _inicio);
    if (elegida == null) return;
    setState(() {
      _inicio = elegida;
      if (!_finElegida || (_fin != null && _fin!.isBefore(elegida))) {
        _fin = elegida;
        _finElegida = false;
      }
      _escribirFechas();
    });
  }

  Future<void> _elegirFin() async {
    final elegida = await _elegirDia(primero: _inicio ?? _primerDia, actual: _fin);
    if (elegida == null) return;
    setState(() {
      _fin = elegida;
      _finElegida = true;
      _escribirFechas();
    });
  }

  /// Deja el formulario como nuevo, salvo el tipo elegido.
  void _limpiar() {
    _version++;
    _inicio = _fin = null;
    _finElegida = false;
    _motivoId = null;
    _paraOtro = false;
    _empleado = null;
    _decision = null;
    for (final controlador in [_textoInicio, _textoFin, _hora, _otro, _comentario]) {
      controlador.clear();
    }
  }

  Future<void> _enviar() async {
    // Lo de un intento anterior ya no vale: se limpia antes de validar.
    setState(() {
      _error = null;
      _exito = null;
    });
    final valido = _clave.currentState!.validate();
    final sinEmpleado = widget.esRrhh && _paraOtro && _empleado == null;
    setState(() => _empleadoFaltante = sinEmpleado);
    if (!valido || sinEmpleado) return;
    if (ref.read(motivosProvider).value == null) {
      setState(() => _error = 'Los motivos aún no están disponibles. Intenta de nuevo.');
      return;
    }
    setState(() => _enviando = true);
    try {
      final otro = _motivoId == motivoOtro;
      final comentario = _comentario.text.trim();
      await ref
          .read(incidenciasApiProvider)
          .registrar(
            tipo: _tipo,
            fechaInicio: _inicio!,
            fechaFin: _esAusencia ? (_fin ?? _inicio) : null,
            horaLlegada: _esAusencia ? null : _hora.text,
            motivoId: otro ? null : _motivoId,
            motivoOtro: otro ? _otro.text.trim() : null,
            comentario: comentario.isEmpty ? null : comentario,
            personaId: widget.esRrhh && _paraOtro ? _empleado!.id : null,
            decision: widget.esRrhh ? _decision : null,
          );
      if (!mounted) return;
      setState(() {
        _limpiar();
        _exito = 'Registro guardado.';
      });
      await ref.read(misIncidenciasProvider.notifier).recargar();
    } on ErrorApi catch (error) {
      if (mounted) setState(() => _error = error.mensaje);
    } catch (_) {
      if (mounted) setState(() => _error = mensajeSinConexion);
    } finally {
      if (mounted) setState(() => _enviando = false);
    }
  }

  Widget _campoFecha(String etiqueta, TextEditingController texto, VoidCallback alTocar, DateTime? valor) =>
      CampoAislado(
        etiqueta: etiqueta,
        controlador: texto,
        soloLectura: true,
        alTocar: alTocar,
        icono: const Icon(Icons.calendar_today),
        validar: (_) => valor == null ? 'Elige una fecha' : null,
      );

  List<Widget> _camposDeRrhh() => [
    Semantics(
      container: true,
      child: DropdownButtonFormField<bool>(
        isExpanded: true,
        initialValue: _paraOtro,
        decoration: const InputDecoration(labelText: 'Registrar para'),
        items: const [
          DropdownMenuItem(value: false, child: Text('Para mí')),
          DropdownMenuItem(value: true, child: Text('Otro empleado')),
        ],
        onChanged: (otro) => setState(() {
          _paraOtro = otro!;
          _empleado = null;
          _empleadoFaltante = false;
        }),
      ),
    ),
    if (_paraOtro)
      SelectorEmpleado(
        elegido: _empleado,
        alCambiar: (empleado) => setState(() {
          _empleado = empleado;
          _empleadoFaltante = false;
        }),
        error: _empleadoFaltante ? 'Elige un empleado' : null,
      ),
    Semantics(
      container: true,
      child: DropdownButtonFormField<String>(
        isExpanded: true,
        initialValue: _decision,
        decoration: const InputDecoration(labelText: 'Decisión'),
        items: [
          for (final estado in ['justificada', 'injustificada'])
            DropdownMenuItem(value: estado, child: Text(etiquetasDeEstadoIncidencia[estado]!)),
        ],
        onChanged: (decision) => setState(() => _decision = decision),
        validator: (decision) => decision == null ? 'Elige una decisión' : null,
      ),
    ),
  ];

  @override
  Widget build(BuildContext context) {
    final colorError = Theme.of(context).colorScheme.error;
    return Card(
      child: Padding(
        padding: const EdgeInsets.all(24),
        child: Form(
          key: _clave,
          child: KeyedSubtree(
            key: ValueKey(_version),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                Text('Nuevo registro', style: Theme.of(context).textTheme.titleMedium),
                const SizedBox(height: 12),
                ...camposSeparados([
                  SegmentedButton<String>(
                    style: const ButtonStyle(shape: WidgetStatePropertyAll(RoundedRectangleBorder())),
                    showSelectedIcon: false,
                    expandedInsets: EdgeInsets.zero,
                    segments: [
                      for (final tipo in etiquetasDeTipoIncidencia.entries)
                        ButtonSegment(value: tipo.key, label: Text(tipo.value)),
                    ],
                    selected: {_tipo},
                    onSelectionChanged: (elegido) => setState(() => _tipo = elegido.first),
                  ),
                  if (widget.esRrhh) ..._camposDeRrhh(),
                  if (_esAusencia) ...[
                    _campoFecha('Fecha de inicio', _textoInicio, _elegirInicio, _inicio),
                    _campoFecha('Fecha final', _textoFin, _elegirFin, _fin),
                  ] else ...[
                    _campoFecha('Fecha', _textoInicio, _elegirInicio, _inicio),
                    CampoAislado(
                      etiqueta: 'Hora de llegada (HH:MM)',
                      controlador: _hora,
                      validar: (texto) => _formatoDeHora.hasMatch(texto ?? '') ? null : 'Escribe la hora como HH:MM',
                    ),
                  ],
                  SelectorMotivo(motivoId: _motivoId, alCambiar: (id) => setState(() => _motivoId = id)),
                  if (_motivoId == motivoOtro)
                    CampoAislado(
                      etiqueta: 'Describe el motivo',
                      controlador: _otro,
                      largoMaximo: _largoMaximoTexto,
                      validar: (texto) => (texto ?? '').trim().isEmpty ? 'Escribe el motivo' : null,
                    ),
                  CampoAislado(
                    etiqueta: 'Comentario (opcional)',
                    controlador: _comentario,
                    largoMaximo: _largoMaximoTexto,
                    lineas: 2,
                  ),
                ]),
                if (_error != null)
                  Padding(
                    padding: const EdgeInsets.only(top: 12),
                    child: Semantics(
                      liveRegion: true,
                      child: Text(_error!, style: TextStyle(color: colorError)),
                    ),
                  ),
                if (_exito != null)
                  Padding(
                    padding: const EdgeInsets.only(top: 12),
                    child: Semantics(
                      liveRegion: true,
                      child: Text(_exito!, style: const TextStyle(color: colorSecundarioOscuro)),
                    ),
                  ),
                const SizedBox(height: 16),
                FilledButton(onPressed: _enviando ? null : _enviar, child: const Text('Registrar')),
              ],
            ),
          ),
        ),
      ),
    );
  }
}
