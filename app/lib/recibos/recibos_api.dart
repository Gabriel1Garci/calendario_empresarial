// Patrón Repositorio / cliente de la API: agrupa las llamadas a `/api/recibos` (los recibos de planillas cerradas de
// la persona con sesión) y entrega objetos. Los montos llegan como texto y se conservan así.

import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../api/cliente_api.dart';
import '../auth/sesion.dart';
import '../planilla/planilla_api.dart';

/// Un recibo propio de la lista "Mis recibos".
class ReciboPropio {
  final int id;
  final PlanillaResumen planilla;
  final String neto;
  final String cerradaEn;

  const ReciboPropio({required this.id, required this.planilla, required this.neto, required this.cerradaEn});

  factory ReciboPropio.fromJson(Map<String, dynamic> json) => ReciboPropio(
    id: json['id'] as int,
    planilla: PlanillaResumen.fromJson(json['planilla'] as Map<String, dynamic>),
    neto: json['neto'].toString(),
    cerradaEn: json['cerrada_en'] as String? ?? '',
  );
}

/// Cliente de las rutas de recibos propios.
class RecibosApi {
  final ClienteApi _api;

  RecibosApi(this._api);

  /// Recibos de planillas cerradas de la persona con sesión, los más recientes primero.
  Future<List<ReciboPropio>> mios() async {
    final json = await _api.get('/recibos/mios') as List<dynamic>;
    return [for (final r in json) ReciboPropio.fromJson(r as Map<String, dynamic>)];
  }

  /// Un recibo propio completo.
  Future<ReciboPlanilla> recibo(int id) async =>
      ReciboPlanilla.fromJson(await _api.get('/recibos/$id') as Map<String, dynamic>);
}

/// Punto único para obtener la API de recibos; las pruebas sustituyen el cliente de red por debajo.
final recibosApiProvider = Provider<RecibosApi>((ref) => RecibosApi(ref.watch(clienteApiProvider)));

/// Lista de "Mis recibos". `autoDispose`, sin reintentos automáticos y atada a la persona con sesión.
final misRecibosProvider = FutureProvider.autoDispose<List<ReciboPropio>>((ref) {
  ref.watch(sesionProvider.select((sesion) => sesion.value?.id));
  return ref.read(recibosApiProvider).mios();
}, retry: (_, _) => null);
