// Patrón Repositorio / cliente de la API: agrupa las llamadas a `/api/feriados` y entrega objetos `Feriado`.
// También guarda en un provider la lista de cada año, que la pantalla observa.

import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../api/cliente_api.dart';
import '../auth/sesion.dart';

class Feriado {
  final int id;
  final DateTime fecha;
  final String nombre;
  final bool activo;

  /// `true` si vino de la carga inicial de feriados nacionales; `false` si lo agregó RRHH.
  final bool precargado;

  const Feriado({
    required this.id,
    required this.fecha,
    required this.nombre,
    required this.activo,
    required this.precargado,
  });

  factory Feriado.fromJson(Map<String, dynamic> json) => Feriado(
    id: json['id'] as int,
    fecha: DateTime.parse(json['fecha'] as String),
    nombre: json['nombre'] as String,
    activo: json['activo'] as bool,
    precargado: json['precargado'] as bool,
  );
}

/// Fecha como la espera la API: AAAA-MM-DD.
String fechaParaApi(DateTime fecha) =>
    '${fecha.year.toString().padLeft(4, '0')}-${fecha.month.toString().padLeft(2, '0')}-${fecha.day.toString().padLeft(2, '0')}';

/// Fecha como se muestra a las personas: DD/MM/AAAA.
String fechaParaPersonas(DateTime fecha) =>
    '${fecha.day.toString().padLeft(2, '0')}/${fecha.month.toString().padLeft(2, '0')}/${fecha.year.toString().padLeft(4, '0')}';

/// "DD/MM/AAAA HH:MM" en hora de Panamá (UTC−5 fijo, sin horario de verano) de un momento que la API envía en UTC.
String fechaHoraPanama(DateTime momentoUtc) {
  final panama = momentoUtc.toUtc().subtract(const Duration(hours: 5));
  final hora = '${panama.hour.toString().padLeft(2, '0')}:${panama.minute.toString().padLeft(2, '0')}';
  return '${fechaParaPersonas(panama)} $hora';
}

class FeriadosApi {
  final ClienteApi _api;

  FeriadosApi(this._api);

  Future<List<Feriado>> listar(int anio) async {
    final json = await _api.get('/feriados?anio=$anio') as List<dynamic>;
    return json.map((f) => Feriado.fromJson(f as Map<String, dynamic>)).toList();
  }

  Future<void> crear(DateTime fecha, String nombre) =>
      _api.post('/feriados', {'fecha': fechaParaApi(fecha), 'nombre': nombre});

  Future<void> editar(int id, {required DateTime fecha, required String nombre, required bool activo}) =>
      _api.put('/feriados/$id', {'fecha': fechaParaApi(fecha), 'nombre': nombre, 'activo': activo});
}

/// Punto único para obtener la API de feriados; las pruebas sustituyen el cliente de red por debajo.
final feriadosApiProvider = Provider<FeriadosApi>((ref) => FeriadosApi(ref.watch(clienteApiProvider)));

/// Feriados de un año. `autoDispose`: se descarta al salir de la pantalla; se vuelve a pedir si cambia la sesión.
final listaFeriadosProvider = FutureProvider.autoDispose.family<List<Feriado>, int>((ref, anio) {
  ref.watch(sesionProvider.select((sesion) => sesion.value?.id));
  return ref.read(feriadosApiProvider).listar(anio);
}, retry: (_, _) => null);
