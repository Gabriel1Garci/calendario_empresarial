// Patrón Repositorio / cliente de la API: agrupa las llamadas a `/api/auditoria` y entrega objetos de valor ya
// convertidos (contrato §2). Los valores anterior y nuevo de cada evento son JSON arbitrario y se guardan tal cual.

import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../api/cliente_api.dart';
import '../auth/sesion.dart';
import '../feriados/feriados_api.dart' show fechaParaApi;
import '../planilla/planilla_api.dart' show PersonaResumen;

/// Quién hizo el evento (`null` en el evento: sistema o correo inexistente).
class ActorAuditoria {
  final int id;
  final String nombreCompleto;

  /// Código del rol, como lo envía la API.
  final String rol;

  const ActorAuditoria({required this.id, required this.nombreCompleto, required this.rol});

  factory ActorAuditoria.fromJson(Map<String, dynamic> json) => ActorAuditoria(
    id: json['id'] as int,
    nombreCompleto: json['nombre_completo'] as String,
    rol: json['rol'] as String,
  );
}

/// Una fila del registro de auditoría.
class EventoAuditoria {
  final int id;

  /// Momento del evento, en UTC.
  final DateTime fechaHora;
  final String accion;

  /// Texto de la acción listo para mostrar.
  final String accionTexto;

  /// Código de categoría (`sesion`, `usuarios`, ... u `otros`).
  final String categoria;
  final ActorAuditoria? actor;
  final PersonaResumen? enNombreDe;
  final String? ip;

  /// JSON tal cual lo guardó la API: objeto, texto, número, lista o `null`.
  final Object? valorAnterior;
  final Object? valorNuevo;

  const EventoAuditoria({
    required this.id,
    required this.fechaHora,
    required this.accion,
    required this.accionTexto,
    required this.categoria,
    required this.actor,
    required this.enNombreDe,
    required this.ip,
    required this.valorAnterior,
    required this.valorNuevo,
  });

  factory EventoAuditoria.fromJson(Map<String, dynamic> json) => EventoAuditoria(
    id: json['id'] as int,
    fechaHora: DateTime.parse(json['fecha_hora'] as String),
    accion: json['accion'] as String,
    accionTexto: json['accion_texto'] as String,
    categoria: json['categoria'] as String,
    actor: json['actor'] == null ? null : ActorAuditoria.fromJson(json['actor'] as Map<String, dynamic>),
    enNombreDe: json['en_nombre_de'] == null
        ? null
        : PersonaResumen.fromJson(json['en_nombre_de'] as Map<String, dynamic>),
    ip: json['ip'] as String?,
    valorAnterior: json['valor_anterior'],
    valorNuevo: json['valor_nuevo'],
  );

  /// Solo hay botón "Ver" si el evento trae algún valor.
  bool get tieneValores => valorAnterior != null || valorNuevo != null;
}

/// Una página de eventos con sus totales.
class PaginaAuditoria {
  final List<EventoAuditoria> eventos;
  final int pagina;
  final int porPagina;
  final int total;
  final int totalPaginas;

  const PaginaAuditoria({
    required this.eventos,
    required this.pagina,
    required this.porPagina,
    required this.total,
    required this.totalPaginas,
  });

  factory PaginaAuditoria.fromJson(Map<String, dynamic> json) => PaginaAuditoria(
    eventos: [for (final e in json['eventos'] as List<dynamic>) EventoAuditoria.fromJson(e as Map<String, dynamic>)],
    pagina: json['pagina'] as int,
    porPagina: json['por_pagina'] as int,
    total: json['total'] as int,
    totalPaginas: json['total_paginas'] as int,
  );
}

/// Persona del desplegable "Persona" del filtro.
class PersonaAuditoria {
  final int id;
  final String nombreCompleto;
  final String rol;

  const PersonaAuditoria({required this.id, required this.nombreCompleto, required this.rol});

  factory PersonaAuditoria.fromJson(Map<String, dynamic> json) => PersonaAuditoria(
    id: json['id'] as int,
    nombreCompleto: json['nombre_completo'] as String,
    rol: json['rol'] as String,
  );
}

/// Cliente de la auditoría (`/api/auditoria`).
class AuditoriaApi {
  final ClienteApi _api;

  const AuditoriaApi(this._api);

  /// Una página de eventos, del más reciente al más antiguo; los filtros ausentes no se envían.
  /// `desde` y `hasta` son días de Panamá (solo se usa su año, mes y día).
  Future<PaginaAuditoria> eventos({
    int pagina = 1,
    int? personaId,
    DateTime? desde,
    DateTime? hasta,
    String? tipo,
  }) async {
    final parametros = [
      'pagina=$pagina',
      if (personaId != null) 'persona_id=$personaId',
      if (desde != null) 'desde=${fechaParaApi(desde)}',
      if (hasta != null) 'hasta=${fechaParaApi(hasta)}',
      if (tipo != null) 'tipo=${Uri.encodeQueryComponent(tipo)}',
    ];
    return PaginaAuditoria.fromJson(await _api.get('/auditoria?${parametros.join('&')}') as Map<String, dynamic>);
  }

  /// Personas que se pueden elegir en el filtro (la API ya le oculta los Admin a RRHH).
  Future<List<PersonaAuditoria>> personas() async => [
    for (final p in await _api.get('/auditoria/personas') as List<dynamic>)
      PersonaAuditoria.fromJson(p as Map<String, dynamic>),
  ];
}

/// Punto único para obtener la API de auditoría; las pruebas sustituyen el cliente de red por debajo.
final auditoriaApiProvider = Provider<AuditoriaApi>((ref) => AuditoriaApi(ref.watch(clienteApiProvider)));

/// Personas del filtro. `autoDispose` y atada a la sesión, como el resto de listas.
final personasAuditoriaProvider = FutureProvider.autoDispose<List<PersonaAuditoria>>((ref) {
  ref.watch(sesionProvider.select((sesion) => sesion.value?.id));
  return ref.watch(auditoriaApiProvider).personas();
});
