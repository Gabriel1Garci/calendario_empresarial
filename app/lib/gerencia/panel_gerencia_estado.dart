// Patrón Estado observable (Riverpod): guarda el panel y los filtros elegidos (departamento, año y mes) y vuelve a
// pedirlo cuando cambian. Un error queda en el estado para mostrarlo con "Reintentar".

import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../auth/sesion.dart';
import 'gerencia_api.dart';
import 'panel_gerencia.dart';

/// `autoDispose`: al salir de la pantalla se descarta, así no sobrevive a un cierre de sesión.
final panelGerenciaProvider = AsyncNotifierProvider.autoDispose<PanelGerenciaNotificador, PanelGerencia>(
  PanelGerenciaNotificador.new,
  // Sin reintentos automáticos: un error se muestra y la persona decide si reintenta.
  retry: (_, _) => null,
);

/// Notificador del panel: carga inicial (mes de hoy, toda la empresa) y recarga con filtros.
class PanelGerenciaNotificador extends AsyncNotifier<PanelGerencia> {
  int? _anio;
  int? _mes;
  int? _departamentoId;

  /// Departamento elegido (`null`: todos).
  int? get departamentoId => _departamentoId;

  @override
  Future<PanelGerencia> build() {
    ref.watch(sesionProvider.select((sesion) => sesion.value?.id));
    return _pedir();
  }

  Future<PanelGerencia> _pedir() =>
      ref.read(gerenciaApiProvider).panel(anio: _anio, mes: _mes, departamentoId: _departamentoId);

  /// Vuelve a pedir con los filtros actuales. `invalidateSelf` rehace `build` conservando el valor anterior, así la
  /// pantalla sigue mostrando los datos viejos (con una barra de progreso) hasta que llega la respuesta.
  Future<void> recargar() async {
    ref.invalidateSelf();
    try {
      await future;
    } catch (_) {
      // El error queda en el estado; la pantalla lo muestra con "Reintentar".
    }
  }

  /// Cambia el departamento (`null`: todos). El período se conserva como el que ya se está viendo.
  Future<void> elegirDepartamento(int? departamentoId) {
    _departamentoId = departamentoId;
    return recargar();
  }

  /// Cambia el año; `anio` y `mes` viajan juntos, así que el mes es el que se está viendo.
  Future<void> elegirAnio(int anio) {
    _fijarPeriodo(anio: anio);
    return recargar();
  }

  /// Cambia el mes; el año es el que se está viendo.
  Future<void> elegirMes(int mes) {
    _fijarPeriodo(mes: mes);
    return recargar();
  }

  void _fijarPeriodo({int? anio, int? mes}) {
    final actual = state.value?.periodo;
    _anio = anio ?? _anio ?? actual?.anio;
    _mes = mes ?? _mes ?? actual?.mes;
  }
}
