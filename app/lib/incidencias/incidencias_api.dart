// Patrón Repositorio / cliente de la API: agrupa las llamadas a `/api/incidencias` (ausencias y tardanzas) y
// entrega objetos `Incidencia` en vez de JSON suelto, para que las pantallas no conozcan las rutas.

import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../api/cliente_api.dart';
import '../auth/sesion.dart';
import '../feriados/feriados_api.dart';
import '../solicitudes/solicitudes_api.dart';

/// Tipo de incidencia (como lo envía la API) -> texto en español.
const etiquetasDeTipoIncidencia = {'ausencia': 'Ausencia', 'tardanza': 'Tardanza'};

/// Estado de una incidencia (como lo envía la API) -> texto en español.
const etiquetasDeEstadoIncidencia = {
  'registrada': 'Por validar',
  'justificada': 'Justificada',
  'injustificada': 'Injustificada',
};

/// Minutos como se muestran: "1 h 30 min", "1 h" o "20 min".
String textoDeMinutos(int minutos) {
  final horas = minutos ~/ 60;
  final resto = minutos % 60;
  if (horas == 0) return '$resto min';
  return resto == 0 ? '$horas h' : '$horas h $resto min';
}

/// Ausencia o tardanza tal como la envía la API.
class Incidencia {
  final int id;
  final String tipo;
  final ResumenConNombre persona;
  final ResumenConNombre departamento;
  final DateTime fechaInicio;
  final DateTime fechaFin;

  /// Días laborables que cubre una ausencia.
  final List<DateTime> dias;

  /// "HH:MM"; solo en tardanzas.
  final String? horaLlegada;

  /// Minutos descontados, calculados por la API; solo en tardanzas.
  final int? minutos;

  /// Nombre del motivo del catálogo o el texto de "Otro".
  final String? motivo;
  final String? comentario;
  final String estado;
  final ResumenConNombre registradaPor;

  /// Fecha de registro en UTC (la API la manda sin zona).
  final DateTime creadaEn;

  const Incidencia({
    required this.id,
    required this.tipo,
    required this.persona,
    required this.departamento,
    required this.fechaInicio,
    required this.fechaFin,
    required this.dias,
    required this.horaLlegada,
    required this.minutos,
    required this.motivo,
    required this.comentario,
    required this.estado,
    required this.registradaPor,
    required this.creadaEn,
  });

  factory Incidencia.fromJson(Map<String, dynamic> json) => Incidencia(
    id: json['id'] as int,
    tipo: json['tipo'] as String,
    persona: ResumenConNombre.fromJson(json['persona'] as Map<String, dynamic>),
    departamento: ResumenConNombre.fromJson(json['departamento'] as Map<String, dynamic>),
    fechaInicio: DateTime.parse(json['fecha_inicio'] as String),
    fechaFin: DateTime.parse(json['fecha_fin'] as String),
    dias: [for (final dia in json['dias'] as List<dynamic>) DateTime.parse(dia as String)],
    horaLlegada: json['hora_llegada'] as String?,
    minutos: json['minutos'] as int?,
    motivo: json['motivo'] as String?,
    comentario: json['comentario'] as String?,
    estado: json['estado'] as String,
    registradaPor: ResumenConNombre.fromJson(json['registrada_por'] as Map<String, dynamic>),
    creadaEn: DateTime.parse('${json['creada_en']}Z'),
  );

  /// Si la registró otra persona (por ejemplo RRHH en nombre de la persona).
  bool get laRegistroOtro => registradaPor.id != persona.id;

  /// Fechas como se muestran: "DD/MM/AAAA", "DD/MM/AAAA – DD/MM/AAAA" o, en tardanzas, "DD/MM/AAAA a las HH:MM".
  String get textoDeFechas {
    final inicio = fechaParaPersonas(fechaInicio);
    if (tipo == 'tardanza') return horaLlegada == null ? inicio : '$inicio a las $horaLlegada';
    return fechaInicio == fechaFin ? inicio : '$inicio – ${fechaParaPersonas(fechaFin)}';
  }

  /// "3 días" (los laborables de una ausencia) o los minutos de una tardanza ("1 h 30 min").
  String get textoDeDuracion {
    if (tipo == 'tardanza') return minutos == null ? '' : textoDeMinutos(minutos!);
    return dias.length == 1 ? '1 día' : '${dias.length} días';
  }
}

class IncidenciasApi {
  final ClienteApi _api;

  IncidenciasApi(this._api);

  List<Incidencia> _lista(dynamic json) =>
      (json as List<dynamic>).map((i) => Incidencia.fromJson(i as Map<String, dynamic>)).toList();

  /// Incidencias de quien tiene la sesión, las más recientes primero.
  Future<List<Incidencia>> mias() async => _lista(await _api.get('/incidencias/mias'));

  /// Incidencias del departamento que lidera el supervisor (solo lectura).
  Future<List<Incidencia>> delDepartamento() async => _lista(await _api.get('/incidencias/departamento'));

  /// Incidencias que espera decidir RRHH.
  Future<List<Incidencia>> pendientes() async => _lista(await _api.get('/incidencias/pendientes'));

  /// Registra una ausencia o tardanza; `personaId` y `decision` solo los acepta la API de RRHH.
  Future<Incidencia> registrar({
    required String tipo,
    required DateTime fechaInicio,
    DateTime? fechaFin,
    String? horaLlegada,
    int? motivoId,
    String? motivoOtro,
    String? comentario,
    int? personaId,
    String? decision,
  }) async {
    final json = await _api.post('/incidencias', {
      'tipo': tipo,
      'fecha_inicio': fechaParaApi(fechaInicio),
      if (fechaFin != null) 'fecha_fin': fechaParaApi(fechaFin),
      'hora_llegada': ?horaLlegada,
      'motivo_id': ?motivoId,
      'motivo_otro': ?motivoOtro,
      'comentario': ?comentario,
      'persona_id': ?personaId,
      'decision': ?decision,
    });
    return Incidencia.fromJson(json as Map<String, dynamic>);
  }

  /// RRHH justifica o no justifica una incidencia registrada (`justificada` o `injustificada`).
  Future<Incidencia> decidir(int id, String decision) async =>
      Incidencia.fromJson(await _api.post('/incidencias/$id/decidir', {'decision': decision}) as Map<String, dynamic>);
}

/// Punto único para obtener la API de incidencias; las pruebas sustituyen el cliente de red por debajo.
final incidenciasApiProvider = Provider<IncidenciasApi>((ref) => IncidenciasApi(ref.watch(clienteApiProvider)));
