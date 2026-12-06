// Patrón Formulario controlado: diálogo para pedir vacaciones o un permiso (o ajustar y reenviar una devuelta).
// Pide la disponibilidad al abrir para bloquear en el calendario los días llenos y muestra dentro el mensaje de la API ante un rechazo.
// También pide el saldo para advertir (sin bloquear) si las vacaciones lo dejarían negativo; si el saldo no carga, el formulario funciona igual.

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../api/cliente_api.dart';
import '../catalogos/catalogos_api.dart';
import '../feriados/feriados_api.dart';
import '../saldo/saldo_api.dart';
import '../tema/tema.dart';
import 'solicitudes_api.dart';

/// Días hacia adelante que se pueden pedir: hoy + 365 son 366 días contando hoy, el máximo que acepta la API.
const _diasPorAdelante = 365;

/// Máximo de caracteres del comentario.
const _largoMaximoComentario = 300;

/// Pasos de 30 minutos entre `entrada` y `salida` ("HH:MM"); si la salida es menor o igual, el horario cruza la medianoche.
List<String> franjasDelHorario(String entrada, String salida) {
  int minutos(String hora) => int.parse(hora.substring(0, 2)) * 60 + int.parse(hora.substring(3, 5));
  final inicio = minutos(entrada);
  var fin = minutos(salida);
  if (fin <= inicio) fin += 24 * 60;
  return [
    for (var m = inicio; m <= fin; m += 30)
      '${((m % 1440) ~/ 60).toString().padLeft(2, '0')}:${(m % 60).toString().padLeft(2, '0')}',
  ];
}

/// Alta (`solicitud == null`) o reenvío de una devuelta. Se cierra con `true` si envió algo.
/// Los parámetros `*Inicial*` precargan valores; las pruebas los usan para no manejar el calendario.
class FormularioSolicitud extends ConsumerStatefulWidget {
  final Solicitud? solicitud;
  final String? tipoInicial;
  final DateTime? fechaInicial;
  final DateTime? fechaFinal;
  final String? horaInicialInicio;
  final String? horaInicialFin;

  const FormularioSolicitud({
    super.key,
    this.solicitud,
    this.tipoInicial,
    this.fechaInicial,
    this.fechaFinal,
    this.horaInicialInicio,
    this.horaInicialFin,
  });

  @override
  ConsumerState<FormularioSolicitud> createState() => _EstadoFormularioSolicitud();
}

class _EstadoFormularioSolicitud extends ConsumerState<FormularioSolicitud> {
  final _clave = GlobalKey<FormState>();
  late final _comentario = TextEditingController(text: widget.solicitud?.comentario);
  late final _textoInicio = TextEditingController();
  late final _textoFin = TextEditingController();
  late String _tipo = widget.solicitud?.tipo ?? widget.tipoInicial ?? 'vacaciones';
  late int? _tipoPermisoId = widget.solicitud?.tipoPermiso?.id;
  late DateTime? _fechaInicio = widget.solicitud?.fechaInicio ?? widget.fechaInicial;
  late DateTime? _fechaFin = widget.solicitud?.fechaFin ?? widget.fechaFinal;
  late String? _horaInicio = widget.solicitud?.horaInicio ?? widget.horaInicialInicio;
  late String? _horaFin = widget.solicitud?.horaFin ?? widget.horaInicialFin;
  Disponibilidad? _disponibilidad;

  /// Saldo disponible en días (decimal); `null` mientras carga o si falló: entonces no hay advertencia.
  double? _saldoDisponible;
  String? _error;
  bool _enviando = false;

  late final DateTime _hoy = _soloFecha(DateTime.now());

  static DateTime _soloFecha(DateTime fecha) => DateTime(fecha.year, fecha.month, fecha.day);

  bool get _esPermiso => _tipo != 'vacaciones';
  bool get _porHoras => _tipo == 'permiso_horas';

  @override
  void initState() {
    super.initState();
    _escribirFechas();
    _cargarDisponibilidad();
    _cargarSaldo();
  }

  @override
  void dispose() {
    _comentario.dispose();
    _textoInicio.dispose();
    _textoFin.dispose();
    super.dispose();
  }

  void _escribirFechas() {
    _textoInicio.text = _fechaInicio == null ? '' : fechaParaPersonas(_fechaInicio!);
    _textoFin.text = _fechaFin == null ? '' : fechaParaPersonas(_fechaFin!);
  }

  Future<void> _cargarDisponibilidad() async {
    try {
      final disponibilidad = await ref
          .read(solicitudesApiProvider)
          .disponibilidad(_hoy, _hoy.add(const Duration(days: _diasPorAdelante)));
      if (mounted) setState(() => _disponibilidad = disponibilidad);
    } on ErrorApi catch (error) {
      if (mounted) setState(() => _error = error.mensaje);
    } catch (_) {
      if (mounted) setState(() => _error = mensajeSinConexion);
    }
  }

  /// El saldo solo sirve para advertir: cualquier fallo se ignora y no toca `_error` ni el botón Enviar.
  Future<void> _cargarSaldo() async {
    try {
      final detalle = await ref.read(saldoApiProvider).mio();
      final disponibles = double.tryParse(detalle.saldo.disponibles);
      if (mounted && disponibles != null) setState(() => _saldoDisponible = disponibles);
    } catch (_) {
      // Sin saldo no hay advertencia; enviar la solicitud sigue siendo posible.
    }
  }

  /// Días calendario de las vacaciones elegidas, o `null` si no es vacaciones o faltan fechas.
  int? get _diasDeVacaciones {
    if (_esPermiso || _fechaInicio == null || _fechaFin == null || _fechaFin!.isBefore(_fechaInicio!)) return null;
    return diasCalendario(_fechaInicio!, _fechaFin!);
  }

  /// "Días solicitados: N." y, si el saldo quedaría negativo, la advertencia resaltada.
  Widget _resumenDeVacaciones(int dias, Color colorError) {
    final aviso = _saldoDisponible == null ? null : AvisoSaldo.calcular(_saldoDisponible!, dias);
    return Padding(
      padding: const EdgeInsets.only(top: 12),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Text('Días solicitados: $dias.'),
          if (aviso != null && aviso.negativo)
            Container(
              width: double.infinity,
              margin: const EdgeInsets.only(top: 8),
              padding: const EdgeInsets.all(12),
              decoration: BoxDecoration(
                color: Theme.of(context).colorScheme.errorContainer,
                border: Border.all(color: colorError),
                borderRadius: BorderRadius.circular(8),
              ),
              child: Text(aviso.texto, style: TextStyle(color: Theme.of(context).colorScheme.onErrorContainer)),
            ),
        ],
      ),
    );
  }

  /// Primer día elegible desde `desde` dentro de la ventana de 366 días contando hoy, o `null` si no hay ninguno.
  DateTime? _primerDiaElegible(DateTime desde) {
    final ultimo = _hoy.add(const Duration(days: _diasPorAdelante));
    for (var dia = desde; !dia.isAfter(ultimo); dia = DateTime(dia.year, dia.month, dia.day + 1)) {
      if (_disponibilidad?.seleccionable(dia, _tipo) ?? true) return dia;
    }
    return null;
  }

  Future<DateTime?> _elegirDia({required DateTime primero, DateTime? actual}) {
    // La fecha actual solo sirve de inicio si está dentro de la ventana y se puede elegir (el selector lo exige).
    final ultimo = _hoy.add(const Duration(days: _diasPorAdelante));
    final inicial =
        (actual != null &&
            !actual.isBefore(primero) &&
            !actual.isAfter(ultimo) &&
            (_disponibilidad?.seleccionable(actual, _tipo) ?? true))
        ? actual
        : _primerDiaElegible(primero);
    if (inicial == null) return Future.value();
    return showDatePicker(
      context: context,
      initialDate: inicial,
      firstDate: primero,
      lastDate: _hoy.add(const Duration(days: _diasPorAdelante)),
      selectableDayPredicate: (dia) => _disponibilidad?.seleccionable(dia, _tipo) ?? true,
    );
  }

  Future<void> _elegirInicio() async {
    final elegida = await _elegirDia(primero: _hoy, actual: _fechaInicio);
    if (elegida == null) return;
    setState(() {
      _fechaInicio = elegida;
      if (_fechaFin != null && _fechaFin!.isBefore(elegida)) _fechaFin = null;
      _horaInicio = null;
      _horaFin = null;
      _escribirFechas();
    });
  }

  Future<void> _elegirFin() async {
    final elegida = await _elegirDia(primero: _fechaInicio ?? _hoy, actual: _fechaFin);
    if (elegida == null) return;
    setState(() {
      _fechaFin = elegida;
      _escribirFechas();
    });
  }

  /// Franjas ("HH:MM") del horario del día de inicio; vacío si aún no hay día o el día no trabaja.
  List<String> get _franjasDelDia {
    final dia = _fechaInicio == null ? null : _disponibilidad?.dia(_fechaInicio!);
    if (dia?.horaEntrada == null || dia?.horaSalida == null) return const [];
    return franjasDelHorario(dia!.horaEntrada!, dia.horaSalida!);
  }

  /// Horas que se pueden elegir en "Hasta": las posteriores a "Desde" (todas menos la primera si aún no se eligió).
  List<String> get _horasDeFin {
    final franjas = _franjasDelDia;
    final posicionDeInicio = _horaInicio == null ? -1 : franjas.indexOf(_horaInicio!);
    return franjas.isEmpty ? franjas : franjas.sublist(posicionDeInicio < 0 ? 1 : posicionDeInicio + 1);
  }

  /// Guarda la hora de inicio y limpia la de fin si dejó de ser posterior a ella.
  void _cambiarHoraDeInicio(String? hora) => setState(() {
    _horaInicio = hora;
    if (!_horasDeFin.contains(_horaFin)) _horaFin = null;
  });

  /// Último día del rango: la fecha de fin, o el de inicio si no se eligió (permiso por horas de un solo día).
  DateTime? get _ultimoDia => _fechaFin ?? _fechaInicio;

  /// Días laborables sin feriado del rango elegido que están en la disponibilidad cargada (el servidor manda).
  List<DateTime> get _diasLaborablesDelRango {
    if (_disponibilidad == null || _fechaInicio == null || _fechaFin?.isBefore(_fechaInicio!) == true) return const [];
    final dias = <DateTime>[];
    for (var dia = _fechaInicio!; !dia.isAfter(_ultimoDia!); dia = DateTime(dia.year, dia.month, dia.day + 1)) {
      final datos = _disponibilidad!.dia(dia);
      if (datos != null && datos.laborable && !datos.feriado) dias.add(dia);
    }
    return dias;
  }

  /// Franjas de 30 minutos elegidas ("HH:MM") que ya están llenas, por cada día laborable del rango que las tiene.
  Map<DateTime, List<String>> get _franjasLlenasElegidas {
    final franjas = _franjasDelDia;
    if (_horaInicio == null || _horaFin == null) return const {};
    final desde = franjas.indexOf(_horaInicio!);
    final hasta = franjas.indexOf(_horaFin!);
    if (desde < 0 || hasta <= desde) return const {};
    final elegidas = franjas.sublist(desde, hasta);
    final llenas = <DateTime, List<String>>{};
    for (final dia in _diasLaborablesDelRango) {
      final delDia = [
        for (final franja in elegidas)
          if (_disponibilidad!.franjaLlena(dia, franja)) franja,
      ];
      if (delDia.isNotEmpty) llenas[dia] = delDia;
    }
    return llenas;
  }

  /// Aviso de franjas llenas: una frase por día afectado.
  String _textoDeFranjasLlenas(Map<DateTime, List<String>> llenas) => [
    for (final entrada in llenas.entries)
      'La franja de las ${entrada.value.join(', ')} del ${fechaParaPersonas(entrada.key)} ya no está disponible en tu departamento.',
  ].join(' ');

  /// Primer día lleno del rango elegido, o `null` si ninguno lo está. El permiso por horas no usa el cupo de día
  /// (solo el de franjas, que se avisa aparte), así que nunca lo bloquea un día lleno.
  DateTime? _primerDiaLleno() {
    if (_porHoras || _disponibilidad == null || _fechaInicio == null) return null;
    for (var dia = _fechaInicio!; !dia.isAfter(_ultimoDia!); dia = DateTime(dia.year, dia.month, dia.day + 1)) {
      if (_disponibilidad!.dia(dia)?.lleno ?? false) return dia;
    }
    return null;
  }

  Map<String, Object?> _cuerpo() {
    final comentario = _comentario.text.trim();
    return {
      'tipo': _tipo,
      if (_esPermiso) 'tipo_permiso_id': _tipoPermisoId,
      'fecha_inicio': fechaParaApi(_fechaInicio!),
      'fecha_fin': fechaParaApi(_porHoras ? _ultimoDia! : _fechaFin!),
      if (_porHoras) 'hora_inicio': _horaInicio,
      if (_porHoras) 'hora_fin': _horaFin,
      if (comentario.isNotEmpty) 'comentario': comentario,
    };
  }

  Future<void> _enviar() async {
    if (!_clave.currentState!.validate()) return;
    final lleno = _primerDiaLleno();
    if (lleno != null) {
      setState(
        () => _error = 'El día ${fechaParaPersonas(lleno)} ya no tiene cupo en tu departamento. Ajusta las fechas.',
      );
      return;
    }
    setState(() {
      _enviando = true;
      _error = null;
    });
    try {
      final api = ref.read(solicitudesApiProvider);
      if (widget.solicitud != null) {
        await api.reenviar(widget.solicitud!.id, _cuerpo());
      } else {
        await api.crear(_cuerpo());
      }
      if (mounted) Navigator.of(context).pop(true);
    } on ErrorApi catch (error) {
      if (mounted) setState(() => _error = error.mensaje);
    } catch (_) {
      if (mounted) setState(() => _error = mensajeSinConexion);
    } finally {
      if (mounted) setState(() => _enviando = false);
    }
  }

  Widget _campoFecha(
    String etiqueta,
    TextEditingController texto,
    VoidCallback alTocar,
    DateTime? valor, {
    bool obligatoria = true,
  }) {
    return TextFormField(
      controller: texto,
      readOnly: true,
      onTap: _disponibilidad == null ? null : alTocar,
      decoration: InputDecoration(labelText: etiqueta, suffixIcon: const Icon(Icons.calendar_today)),
      validator: (_) => obligatoria && valor == null ? 'Elige una fecha' : null,
    );
  }

  Widget _desplegableDeHora(
    String etiqueta,
    String? valor,
    List<String> opciones,
    ValueChanged<String?> alCambiar, {
    Key? clave,
  }) {
    return DropdownButtonFormField<String>(
      key: clave,
      initialValue: opciones.contains(valor) ? valor : null,
      decoration: InputDecoration(labelText: etiqueta),
      items: [for (final hora in opciones) DropdownMenuItem(value: hora, child: Text(hora))],
      onChanged: alCambiar,
      validator: (elegida) => elegida == null ? 'Elige una hora' : null,
    );
  }

  Widget _selectorDeTipoDePermiso() {
    final tipos = ref.watch(tiposPermisoProvider);
    return tipos.when(
      loading: () => const Padding(padding: EdgeInsets.all(8), child: LinearProgressIndicator()),
      error: (_, _) => const Text('No se pudieron cargar los tipos de permiso.'),
      data: (lista) {
        final activos = lista.where((tipo) => tipo.activo).toList();
        return DropdownButtonFormField<int>(
          initialValue: activos.any((tipo) => tipo.id == _tipoPermisoId) ? _tipoPermisoId : null,
          decoration: const InputDecoration(labelText: 'Tipo de permiso'),
          items: [for (final tipo in activos) DropdownMenuItem(value: tipo.id, child: Text(tipo.nombre))],
          onChanged: (id) => setState(() => _tipoPermisoId = id),
          validator: (id) => id == null ? 'Elige un tipo de permiso' : null,
        );
      },
    );
  }

  @override
  Widget build(BuildContext context) {
    final franjas = _franjasDelDia;
    final llenas = _franjasLlenasElegidas;
    final colorError = Theme.of(context).colorScheme.error;
    return AlertDialog(
      title: Text(widget.solicitud == null ? 'Nueva solicitud' : 'Ajustar y reenviar'),
      content: SizedBox(
        width: 460,
        child: Form(
          key: _clave,
          child: SingleChildScrollView(
            child: Column(
              mainAxisSize: MainAxisSize.min,
              children: [
                DropdownButtonFormField<String>(
                  initialValue: _tipo,
                  decoration: const InputDecoration(labelText: 'Tipo de solicitud'),
                  items: [
                    for (final entrada in etiquetasDeTipoSolicitud.entries)
                      DropdownMenuItem(value: entrada.key, child: Text(entrada.value)),
                  ],
                  onChanged: (tipo) => setState(() {
                    _tipo = tipo!;
                    _fechaInicio = null;
                    _fechaFin = null;
                    _horaInicio = null;
                    _horaFin = null;
                    _escribirFechas();
                  }),
                ),
                if (_esPermiso) _selectorDeTipoDePermiso(),
                _campoFecha('Fecha de inicio', _textoInicio, _elegirInicio, _fechaInicio),
                // En por horas la fecha de fin es opcional: vacía, el permiso es de un solo día.
                _campoFecha('Fecha de fin', _textoFin, _elegirFin, _fechaFin, obligatoria: !_porHoras),
                if (_porHoras) ...[
                  _desplegableDeHora(
                    'Desde',
                    _horaInicio,
                    franjas.isEmpty ? franjas : franjas.sublist(0, franjas.length - 1),
                    _cambiarHoraDeInicio,
                  ),
                  _desplegableDeHora(
                    'Hasta',
                    _horaFin,
                    _horasDeFin,
                    (hora) => setState(() => _horaFin = hora),
                    // Al cambiar "Desde" las opciones cambian: la clave reconstruye el campo con su valor ya ajustado.
                    clave: ValueKey('hasta-$_horaInicio'),
                  ),
                  if (llenas.isNotEmpty)
                    Padding(
                      padding: const EdgeInsets.only(top: 12),
                      child: Text(_textoDeFranjasLlenas(llenas), style: TextStyle(color: colorError)),
                    ),
                ],
                if (_diasDeVacaciones case final dias?) _resumenDeVacaciones(dias, colorError),
                TextFormField(
                  controller: _comentario,
                  maxLength: _largoMaximoComentario,
                  maxLines: 2,
                  decoration: const InputDecoration(labelText: 'Comentario (opcional)'),
                ),
                if (_error != null)
                  Padding(
                    padding: const EdgeInsets.only(top: 12),
                    child: Text(_error!, style: TextStyle(color: colorError)),
                  ),
              ],
            ),
          ),
        ),
      ),
      actions: [
        TextButton(onPressed: _enviando ? null : () => Navigator.of(context).pop(false), child: const Text('Cancelar')),
        FilledButton(
          style: FilledButton.styleFrom(minimumSize: tamanoBotonDialogo),
          onPressed: (_enviando || _disponibilidad == null) ? null : _enviar,
          child: const Text('Enviar'),
        ),
      ],
    );
  }
}
