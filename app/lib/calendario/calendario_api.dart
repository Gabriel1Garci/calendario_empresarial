// Patrón Repositorio / cliente de la API: agrupa la llamada a `/api/calendario` y entrega un `CalendarioEquipo`
// con los días ya indexados por fecha, para que las vistas no conozcan el JSON.

import 'dart:collection';

import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../api/cliente_api.dart';
import '../auth/sesion.dart';
import '../feriados/feriados_api.dart';
import 'fechas_calendario.dart';

/// Mapa cuya clave es una fecha: ignora la hora al guardar y al buscar, así `mapa[dia]` funciona con cualquier DateTime.
class MapaPorFecha<V> extends MapBase<DateTime, V> {
  final Map<DateTime, V> _datos = {};

  @override
  V? operator [](Object? clave) => clave is DateTime ? _datos[soloFecha(clave)] : null;

  @override
  void operator []=(DateTime clave, V valor) => _datos[soloFecha(clave)] = valor;

  @override
  void clear() => _datos.clear();

  @override
  Iterable<DateTime> get keys => _datos.keys;

  @override
  V? remove(Object? clave) => clave is DateTime ? _datos.remove(soloFecha(clave)) : null;
}

/// Un evento del calendario (vacaciones, permiso, ausencia, tardanza u horas extra) de una persona; `tipoPermiso` es el nombre del tipo y solo llega si quien consulta puede verlo.
class EventoCalendario {
  final String tipo;
  final int personaId;
  final String persona;
  final String departamento;
  final List<DateTime> fechas;
  final String? horaInicio;
  final String? horaFin;
  final String? tipoPermiso;

  /// Motivo de una ausencia o tardanza; solo llega a quien puede verlo.
  final String? motivo;
  final bool esMio;

  const EventoCalendario({
    required this.tipo,
    required this.personaId,
    required this.persona,
    required this.departamento,
    required this.fechas,
    this.horaInicio,
    this.horaFin,
    this.tipoPermiso,
    this.motivo,
    required this.esMio,
  });

  factory EventoCalendario.fromJson(Map<String, dynamic> json) {
    final tipoPermiso = json['tipo_permiso'] as Map<String, dynamic>?;
    return EventoCalendario(
      tipo: json['tipo'] as String,
      personaId: (json['persona'] as Map<String, dynamic>)['id'] as int,
      persona: (json['persona'] as Map<String, dynamic>)['nombre_completo'] as String,
      departamento: (json['departamento'] as Map<String, dynamic>)['nombre'] as String,
      fechas: [for (final f in json['fechas'] as List<dynamic>) DateTime.parse(f as String)],
      horaInicio: json['hora_inicio'] as String?,
      horaFin: json['hora_fin'] as String?,
      tipoPermiso: tipoPermiso?['nombre'] as String?,
      motivo: json['motivo'] as String?,
      esMio: json['es_mio'] as bool,
    );
  }
}

/// Estado de un día del departamento que se mira: si se trabaja y si ya no tiene cupo (candado).
class DiaCalendario {
  final DateTime fecha;
  final bool laborable;
  final bool lleno;

  const DiaCalendario({required this.fecha, required this.laborable, required this.lleno});

  factory DiaCalendario.fromJson(Map<String, dynamic> json) => DiaCalendario(
    fecha: DateTime.parse(json['fecha'] as String),
    laborable: json['laborable'] as bool,
    lleno: json['lleno'] as bool,
  );
}

/// Lo que responde la API para un rango: feriados, días y eventos. `departamento` es null al ver toda la empresa.
class CalendarioEquipo {
  final String? departamento;
  final Map<DateTime, String> feriados;
  final Map<DateTime, DiaCalendario> dias;
  final List<EventoCalendario> eventos;

  CalendarioEquipo({
    this.departamento,
    Map<DateTime, String> feriados = const {},
    Map<DateTime, DiaCalendario> dias = const {},
    this.eventos = const [],
  }) : feriados = MapaPorFecha<String>()..addAll(feriados),
       dias = MapaPorFecha<DiaCalendario>()..addAll(dias);

  factory CalendarioEquipo.fromJson(Map<String, dynamic> json) {
    final departamento = json['departamento'] as Map<String, dynamic>?;
    return CalendarioEquipo(
      departamento: departamento?['nombre'] as String?,
      feriados: {
        for (final f in json['feriados'] as List<dynamic>)
          DateTime.parse((f as Map<String, dynamic>)['fecha'] as String): f['nombre'] as String,
      },
      dias: {
        for (final d in json['dias'] as List<dynamic>)
          DateTime.parse((d as Map<String, dynamic>)['fecha'] as String): DiaCalendario.fromJson(d),
      },
      eventos: [
        for (final e in json['eventos'] as List<dynamic>) EventoCalendario.fromJson(e as Map<String, dynamic>),
      ],
    );
  }

  /// Los eventos que ocupan ese día (la hora del DateTime recibido no cuenta).
  List<EventoCalendario> eventosDe(DateTime dia) {
    final clave = soloFecha(dia);
    return [
      for (final e in eventos)
        if (e.fechas.any((f) => soloFecha(f) == clave)) e,
    ];
  }
}

class CalendarioApi {
  final ClienteApi _api;

  CalendarioApi(this._api);

  /// Quién está fuera entre dos fechas; `departamentoId` solo se envía para filtrar (RRHH y Gerencia).
  Future<CalendarioEquipo> consultar(DateTime desde, DateTime hasta, {int? departamentoId}) async {
    final json = await _api.get(
      '/calendario?desde=${fechaParaApi(desde)}&hasta=${fechaParaApi(hasta)}'
      '${departamentoId == null ? '' : '&departamento_id=$departamentoId'}',
    );
    return CalendarioEquipo.fromJson(json as Map<String, dynamic>);
  }
}

/// Punto único para obtener la API del calendario; las pruebas sustituyen el cliente de red por debajo.
final calendarioApiProvider = Provider<CalendarioApi>((ref) => CalendarioApi(ref.watch(clienteApiProvider)));
