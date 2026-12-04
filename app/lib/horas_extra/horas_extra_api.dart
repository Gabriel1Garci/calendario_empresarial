// Patrón Repositorio / cliente de la API: agrupa las llamadas a `/api/horas-extra` y entrega objetos `HorasExtra`
// en vez de JSON suelto. Las horas son locales de Panamá (sin zona) y los decimales llegan como texto.

import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../api/cliente_api.dart';
import '../auth/sesion.dart';
import '../feriados/feriados_api.dart';
import '../incidencias/incidencias_api.dart';
import '../solicitudes/solicitudes_api.dart';

/// Estado de un registro (como lo envía la API) -> texto en español.
const etiquetasDeEstadoHorasExtra = {
  'pendiente_supervisor': 'Pendiente de supervisor',
  'pendiente_rrhh': 'Pendiente de RRHH',
  'confirmada': 'Confirmada',
  'rechazada': 'Rechazada',
};

/// "AAAA-MM-DDTHH:MM" local, sin zona, como lo espera la API. Nunca pasa por UTC.
String momentoParaApi(DateTime dia, String hora) => '${fechaParaApi(dia)}T$hora';

/// "HH:MM" de un momento local.
String horaParaPersonas(DateTime momento) =>
    '${momento.hour.toString().padLeft(2, '0')}:${momento.minute.toString().padLeft(2, '0')}';

/// Un decimal que la API envía como texto; se conserva tal cual, sin pasar por `double`.
String? _decimal(Object? valor) => valor?.toString();

/// Una franja del desglose: partida por día, período y tipo de día.
class Tramo {
  final DateTime fecha;
  final DateTime inicio;
  final DateTime fin;
  final String horas;

  /// `diurno` o `nocturno`.
  final String periodo;

  /// `laborable`, `descanso` o `feriado`.
  final String tipoDia;
  final String factorArt33;
  final String recargoDia;
  final bool excedeTope;
  final String factorTotal;

  /// `null` si la persona no tiene salario o no puede verse.
  final String? monto;

  const Tramo({
    required this.fecha,
    required this.inicio,
    required this.fin,
    required this.horas,
    required this.periodo,
    required this.tipoDia,
    required this.factorArt33,
    required this.recargoDia,
    required this.excedeTope,
    required this.factorTotal,
    required this.monto,
  });

  factory Tramo.fromJson(Map<String, dynamic> json) => Tramo(
    fecha: DateTime.parse(json['fecha'] as String),
    inicio: DateTime.parse(json['inicio'] as String),
    fin: DateTime.parse(json['fin'] as String),
    horas: _decimal(json['horas'])!,
    periodo: json['periodo'] as String,
    tipoDia: json['tipo_dia'] as String,
    factorArt33: _decimal(json['factor_art33'])!,
    recargoDia: _decimal(json['recargo_dia'])!,
    excedeTope: json['excede_tope'] as bool,
    factorTotal: _decimal(json['factor_total'])!,
    monto: _decimal(json['monto']),
  );
}

/// Tramos con sus totales y advertencias.
class Desglose {
  final List<Tramo> tramos;
  final String totalHoras;
  final String? totalMonto;
  final List<String> advertencias;

  const Desglose({
    required this.tramos,
    required this.totalHoras,
    required this.totalMonto,
    required this.advertencias,
  });

  factory Desglose.fromJson(Map<String, dynamic> json) => Desglose(
    tramos: [for (final t in json['tramos'] as List<dynamic>) Tramo.fromJson(t as Map<String, dynamic>)],
    totalHoras: _decimal(json['total_horas'])!,
    totalMonto: _decimal(json['total_monto']),
    advertencias: [for (final a in json['advertencias'] as List<dynamic>) a as String],
  );
}

/// Registro de horas extra tal como lo envía la API.
class HorasExtra {
  final int id;
  final ResumenConNombre persona;
  final ResumenConNombre departamento;

  /// Hora local de Panamá, sin zona.
  final DateTime inicio;
  final DateTime fin;
  final String? comentario;
  final String estado;
  final String? motivoRechazo;

  /// `null` en una rechazada (y si la API no lo calculó).
  final Desglose? desglose;

  /// Fecha de registro en UTC (la API la manda sin zona).
  final DateTime registradaEn;

  const HorasExtra({
    required this.id,
    required this.persona,
    required this.departamento,
    required this.inicio,
    required this.fin,
    required this.comentario,
    required this.estado,
    required this.motivoRechazo,
    required this.desglose,
    required this.registradaEn,
  });

  factory HorasExtra.fromJson(Map<String, dynamic> json) => HorasExtra(
    id: json['id'] as int,
    persona: ResumenConNombre.fromJson(json['persona'] as Map<String, dynamic>),
    departamento: ResumenConNombre.fromJson(json['departamento'] as Map<String, dynamic>),
    inicio: DateTime.parse(json['inicio'] as String),
    fin: DateTime.parse(json['fin'] as String),
    comentario: json['comentario'] as String?,
    estado: json['estado'] as String,
    motivoRechazo: json['motivo_rechazo'] as String?,
    desglose: json['desglose'] == null ? null : Desglose.fromJson(json['desglose'] as Map<String, dynamic>),
    registradaEn: DateTime.parse('${json['registrada_en']}Z'),
  );

  /// Duración en minutos, calculada con fechas UTC para que un cambio de hora del equipo no la altere.
  int get minutos => DateTime.utc(
    fin.year,
    fin.month,
    fin.day,
    fin.hour,
    fin.minute,
  ).difference(DateTime.utc(inicio.year, inicio.month, inicio.day, inicio.hour, inicio.minute)).inMinutes;

  /// Si termina otro día (incluida la medianoche exacta).
  bool get cruzaMedianoche => DateTime(fin.year, fin.month, fin.day) != DateTime(inicio.year, inicio.month, inicio.day);

  /// "27/11/2026 17:00 – 20:00" o, si cruza la medianoche, "27/11/2026 22:00 – 28/11/2026 01:00".
  String get textoDeHorario {
    final desde = '${fechaParaPersonas(inicio)} ${horaParaPersonas(inicio)}';
    final hasta = cruzaMedianoche
        ? '${fechaParaPersonas(fin)} ${horaParaPersonas(fin)}'
        : horaParaPersonas(fin);
    return '$desde – $hasta';
  }

  /// Duración como se muestra: "3 h" o "2 h 30 min".
  String get textoDeDuracion => textoDeMinutos(minutos);
}

class HorasExtraApi {
  final ClienteApi _api;

  HorasExtraApi(this._api);

  List<HorasExtra> _lista(dynamic json) =>
      (json as List<dynamic>).map((h) => HorasExtra.fromJson(h as Map<String, dynamic>)).toList();

  HorasExtra _una(dynamic json) => HorasExtra.fromJson(json as Map<String, dynamic>);

  /// Registros de quien tiene la sesión, los más recientes primero.
  Future<List<HorasExtra>> mias() async => _lista(await _api.get('/horas-extra/mias'));

  /// Registros que espera aprobar el supervisor.
  Future<List<HorasExtra>> bandejaSupervisor() async => _lista(await _api.get('/horas-extra/bandeja-supervisor'));

  /// Registros que espera confirmar RRHH.
  Future<List<HorasExtra>> bandejaRrhh() async => _lista(await _api.get('/horas-extra/bandeja-rrhh'));

  /// Registra horas extra; `inicio` y `fin` son "AAAA-MM-DDTHH:MM" locales (ver `momentoParaApi`).
  Future<HorasExtra> registrar({required String inicio, required String fin, String? comentario}) async =>
      _una(await _api.post('/horas-extra', {'inicio': inicio, 'fin': fin, 'comentario': ?comentario}));

  /// El supervisor aprueba su nivel.
  Future<HorasExtra> aprobarSupervisor(int id) async => _una(await _api.post('/horas-extra/$id/aprobar-supervisor'));

  /// RRHH confirma y la API congela el desglose.
  Future<HorasExtra> confirmar(int id) async => _una(await _api.post('/horas-extra/$id/confirmar'));

  /// El supervisor o RRHH rechaza con motivo.
  Future<HorasExtra> rechazar(int id, String motivo) async =>
      _una(await _api.post('/horas-extra/$id/rechazar', {'motivo': motivo}));
}

/// Punto único para obtener la API de horas extra; las pruebas sustituyen el cliente de red por debajo.
final horasExtraApiProvider = Provider<HorasExtraApi>((ref) => HorasExtraApi(ref.watch(clienteApiProvider)));
