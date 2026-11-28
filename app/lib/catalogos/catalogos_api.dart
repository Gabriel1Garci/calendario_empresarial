// Patrón Repositorio / cliente de la API: agrupa las llamadas a `/api/catalogos/*` (tipos de permiso,
// motivos y recargos de horas extra) y los providers que guardan cada lista para las pantallas.

import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../api/cliente_api.dart';
import '../auth/sesion.dart';

class TipoPermiso {
  final int id;
  final String nombre;
  final bool conGocePorDefecto;
  final bool activo;

  const TipoPermiso({required this.id, required this.nombre, required this.conGocePorDefecto, required this.activo});

  factory TipoPermiso.fromJson(Map<String, dynamic> json) => TipoPermiso(
    id: json['id'] as int,
    nombre: json['nombre'] as String,
    conGocePorDefecto: json['con_goce_por_defecto'] as bool,
    activo: json['activo'] as bool,
  );
}

/// Motivo de ausencia o tardanza.
class Motivo {
  final int id;
  final String nombre;
  final bool activo;

  const Motivo({required this.id, required this.nombre, required this.activo});

  factory Motivo.fromJson(Map<String, dynamic> json) =>
      Motivo(id: json['id'] as int, nombre: json['nombre'] as String, activo: json['activo'] as bool);
}

class CatalogosApi {
  final ClienteApi _api;

  CatalogosApi(this._api);

  Future<List<TipoPermiso>> tiposPermiso() async {
    final json = await _api.get('/catalogos/tipos-permiso') as List<dynamic>;
    return json.map((t) => TipoPermiso.fromJson(t as Map<String, dynamic>)).toList();
  }

  Future<void> crearTipoPermiso(String nombre, bool conGoce) =>
      _api.post('/catalogos/tipos-permiso', {'nombre': nombre, 'con_goce_por_defecto': conGoce});

  Future<void> editarTipoPermiso(int id, String nombre, bool conGoce, bool activo) =>
      _api.put('/catalogos/tipos-permiso/$id', {'nombre': nombre, 'con_goce_por_defecto': conGoce, 'activo': activo});

  Future<List<Motivo>> motivos() async {
    final json = await _api.get('/catalogos/motivos') as List<dynamic>;
    return json.map((m) => Motivo.fromJson(m as Map<String, dynamic>)).toList();
  }

  Future<void> crearMotivo(String nombre) => _api.post('/catalogos/motivos', {'nombre': nombre});

  Future<void> editarMotivo(int id, String nombre, bool activo) =>
      _api.put('/catalogos/motivos/$id', {'nombre': nombre, 'activo': activo});

  /// Los 13 valores de recargos y topes, como texto decimal (por ejemplo "1.25").
  Future<Map<String, String>> recargos() async {
    final json = await _api.get('/catalogos/recargos') as Map<String, dynamic>;
    return json.map((clave, valor) => MapEntry(clave, valor.toString()));
  }

  Future<void> guardarRecargos(Map<String, String> valores) => _api.put('/catalogos/recargos', valores);
}

/// Punto único para obtener la API de catálogos; las pruebas sustituyen el cliente de red por debajo.
final catalogosApiProvider = Provider<CatalogosApi>((ref) => CatalogosApi(ref.watch(clienteApiProvider)));

/// Las listas son `autoDispose` (se descartan al salir de la pantalla) y se piden de nuevo si cambia la sesión.
/// Sin reintentos automáticos: un error se muestra y la persona decide si reintenta.
final tiposPermisoProvider = FutureProvider.autoDispose<List<TipoPermiso>>((ref) {
  ref.watch(sesionProvider.select((sesion) => sesion.value?.id));
  return ref.read(catalogosApiProvider).tiposPermiso();
}, retry: (_, _) => null);

final motivosProvider = FutureProvider.autoDispose<List<Motivo>>((ref) {
  ref.watch(sesionProvider.select((sesion) => sesion.value?.id));
  return ref.read(catalogosApiProvider).motivos();
}, retry: (_, _) => null);

final recargosProvider = FutureProvider.autoDispose<Map<String, String>>((ref) {
  ref.watch(sesionProvider.select((sesion) => sesion.value?.id));
  return ref.read(catalogosApiProvider).recargos();
}, retry: (_, _) => null);
