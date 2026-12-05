// Patrón Repositorio / cliente de la API: agrupa la llamada a `/api/gerencia/panel` y entrega un `PanelGerencia`.

import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../api/cliente_api.dart';
import '../auth/sesion.dart';
import 'panel_gerencia.dart';

/// Cliente del panel de Gerencia (`/api/gerencia/panel`).
class GerenciaApi {
  final ClienteApi _api;

  const GerenciaApi(this._api);

  /// El panel; sin parámetros la API usa el mes de hoy y toda la empresa. `anio` y `mes` van siempre juntos.
  Future<PanelGerencia> panel({int? anio, int? mes, int? departamentoId}) async {
    final parametros = [
      if (anio != null) 'anio=$anio',
      if (mes != null) 'mes=$mes',
      if (departamentoId != null) 'departamento_id=$departamentoId',
    ];
    final consulta = parametros.isEmpty ? '' : '?${parametros.join('&')}';
    return PanelGerencia.fromJson(await _api.get('/gerencia/panel$consulta') as Map<String, dynamic>);
  }
}

/// Punto único para obtener la API de Gerencia; las pruebas sustituyen el cliente de red por debajo.
final gerenciaApiProvider = Provider<GerenciaApi>((ref) => GerenciaApi(ref.watch(clienteApiProvider)));
