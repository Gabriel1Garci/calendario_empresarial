// Patrón Formulario controlado: tarjeta para registrar horas extra (fecha, hora de inicio y de fin en bloques de
// 30 minutos, casilla "Termina al día siguiente" y comentario). Muestra el total antes de enviar. Al registrar
// limpia los campos y recarga el historial; si la API rechaza, conserva lo escrito.

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../api/cliente_api.dart';
import '../feriados/feriados_api.dart';
import '../tema/campo_aislado.dart';
import '../tema/campos_separados.dart';
import '../incidencias/incidencias_api.dart';
import '../tema/tema.dart';
import 'horas_extra_api.dart';
import 'mis_horas_extra.dart';

/// Días hacia atrás que se pueden registrar (el mismo plazo que acepta la API).
const _diasHaciaAtras = 60;

/// Máximo de caracteres del comentario.
const _largoMaximoComentario = 300;

const _minutosDeUnDia = 24 * 60;

/// Las horas del día en bloques de 30 minutos: "00:00", "00:30", ... "23:30".
final horasEnBloquesDe30 = [
  for (var minutos = 0; minutos < _minutosDeUnDia; minutos += 30)
    '${(minutos ~/ 60).toString().padLeft(2, '0')}:${(minutos % 60).toString().padLeft(2, '0')}',
];

/// Minutos desde la medianoche de una hora "HH:MM".
int _minutosDeLaHora(String hora) => int.parse(hora.substring(0, 2)) * 60 + int.parse(hora.substring(3));

class FormularioHorasExtra extends ConsumerStatefulWidget {
  /// Día de hoy; las pruebas lo fijan, en la app es `DateTime.now()`.
  final DateTime hoy;

  const FormularioHorasExtra({super.key, required this.hoy});

  @override
  ConsumerState<FormularioHorasExtra> createState() => _EstadoFormularioHorasExtra();
}

class _EstadoFormularioHorasExtra extends ConsumerState<FormularioHorasExtra> {
  final _clave = GlobalKey<FormState>();
  final _textoFecha = TextEditingController();
  final _comentario = TextEditingController();
  DateTime? _fecha;
  String? _horaInicio;
  String? _horaFin;
  bool _alDiaSiguiente = false;

  /// Cambia al limpiar: con una clave nueva los campos del formulario se vuelven a crear vacíos.
  int _version = 0;
  String? _error;
  String? _exito;
  bool _enviando = false;

  late final DateTime _hoy = DateTime(widget.hoy.year, widget.hoy.month, widget.hoy.day);
  late final DateTime _primerDia = DateTime(_hoy.year, _hoy.month, _hoy.day - _diasHaciaAtras);

  @override
  void dispose() {
    _textoFecha.dispose();
    _comentario.dispose();
    super.dispose();
  }

  /// Duración en minutos según las horas y la casilla; `null` si falta una hora. Se calcula con minutos del día
  /// (no con fechas) para que un cambio de hora del equipo no la altere.
  int? get _minutosTotales {
    if (_horaInicio == null || _horaFin == null) return null;
    return _minutosDeLaHora(_horaFin!) - _minutosDeLaHora(_horaInicio!) + (_alDiaSiguiente ? _minutosDeUnDia : 0);
  }

  /// La duración solo vale si es positiva y no pasa de 24 horas.
  int? get _totalValido {
    final total = _minutosTotales;
    return total != null && total > 0 && total <= _minutosDeUnDia ? total : null;
  }

  String? _validarFin(String? hora) {
    if (hora == null) return 'Elige la hora de fin';
    final total = _minutosTotales;
    if (total == null) return null;
    if (total <= 0) return 'La hora de fin debe ser posterior a la de inicio.';
    if (total > _minutosDeUnDia) return 'El registro no puede pasar de 24 horas.';
    return null;
  }

  Future<void> _elegirFecha() async {
    final dentro = _fecha != null && !_fecha!.isBefore(_primerDia) && !_fecha!.isAfter(_hoy);
    final elegida = await showDatePicker(
      context: context,
      initialDate: dentro ? _fecha : _hoy,
      firstDate: _primerDia,
      lastDate: _hoy,
    );
    if (elegida == null) return;
    setState(() {
      _fecha = elegida;
      _textoFecha.text = fechaParaPersonas(elegida);
    });
  }

  /// Deja el formulario como nuevo.
  void _limpiar() {
    _version++;
    _fecha = _horaInicio = _horaFin = null;
    _alDiaSiguiente = false;
    _textoFecha.clear();
    _comentario.clear();
  }

  Future<void> _enviar() async {
    // Lo de un intento anterior ya no vale: se limpia antes de validar.
    setState(() {
      _error = null;
      _exito = null;
    });
    if (!_clave.currentState!.validate()) return;
    setState(() => _enviando = true);
    try {
      final dia = _fecha!;
      // Sumar el día al calendario (no una Duration) evita errores en los cambios de mes, año y hora.
      final diaDelFin = _alDiaSiguiente ? DateTime(dia.year, dia.month, dia.day + 1) : dia;
      final comentario = _comentario.text.trim();
      await ref
          .read(horasExtraApiProvider)
          .registrar(
            inicio: momentoParaApi(dia, _horaInicio!),
            fin: momentoParaApi(diaDelFin, _horaFin!),
            comentario: comentario.isEmpty ? null : comentario,
          );
      if (!mounted) return;
      setState(() {
        _limpiar();
        _exito = 'Registro guardado.';
      });
      await ref.read(misHorasExtraProvider.notifier).recargar();
    } on ErrorApi catch (error) {
      if (mounted) setState(() => _error = error.mensaje);
    } catch (_) {
      if (mounted) setState(() => _error = mensajeSinConexion);
    } finally {
      if (mounted) setState(() => _enviando = false);
    }
  }

  Widget _desplegableDeHora(String etiqueta, String? valor, ValueChanged<String?> alCambiar, String? Function(String?) validar) =>
      Semantics(
        container: true,
        child: DropdownButtonFormField<String>(
          isExpanded: true,
          initialValue: valor,
          decoration: InputDecoration(labelText: etiqueta),
          items: [for (final hora in horasEnBloquesDe30) DropdownMenuItem(value: hora, child: Text(hora))],
          onChanged: alCambiar,
          validator: validar,
        ),
      );

  @override
  Widget build(BuildContext context) {
    final colorError = Theme.of(context).colorScheme.error;
    final total = _totalValido;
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
                  CampoAislado(
                    etiqueta: 'Fecha',
                    controlador: _textoFecha,
                    soloLectura: true,
                    alTocar: _elegirFecha,
                    icono: const Icon(Icons.calendar_today),
                    validar: (_) => _fecha == null ? 'Elige una fecha' : null,
                  ),
                  _desplegableDeHora(
                    'Hora de inicio',
                    _horaInicio,
                    (hora) => setState(() => _horaInicio = hora),
                    (hora) => hora == null ? 'Elige la hora de inicio' : null,
                  ),
                  _desplegableDeHora('Hora de fin', _horaFin, (hora) => setState(() => _horaFin = hora), _validarFin),
                ]),
                CheckboxListTile(
                  contentPadding: EdgeInsets.zero,
                  controlAffinity: ListTileControlAffinity.leading,
                  title: const Text('Termina al día siguiente'),
                  value: _alDiaSiguiente,
                  onChanged: (marcada) => setState(() => _alDiaSiguiente = marcada ?? false),
                ),
                if (total != null)
                  Semantics(
                    liveRegion: true,
                    child: Text('Total: ${textoDeMinutos(total)}', style: Theme.of(context).textTheme.titleSmall),
                  ),
                const SizedBox(height: separacionEntreCampos),
                CampoAislado(
                  etiqueta: 'Comentario (opcional)',
                  controlador: _comentario,
                  largoMaximo: _largoMaximoComentario,
                  lineas: 2,
                ),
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
