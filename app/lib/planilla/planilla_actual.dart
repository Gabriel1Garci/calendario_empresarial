// Patrón Estado observable (Riverpod): guarda las quincenas generadas y la que se está viendo, y avisa a la pantalla
// cuando cambia. Las acciones que la API puede rechazar (generar, recalcular, cerrar) lanzan `ErrorApi` para que
// quien las llamó muestre el mensaje; el estado solo cambia cuando la API aceptó.

import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../auth/sesion.dart';
import 'planilla_api.dart';

/// Las quincenas existentes y el detalle de la que está abierta (`null` si todavía no se generó ninguna).
class DatosPlanilla {
  final List<PlanillaResumen> lista;
  final PlanillaDetalle? abierta;

  const DatosPlanilla({required this.lista, required this.abierta});
}

/// `autoDispose`: al salir de la pantalla se descarta, así no sobrevive a un cierre de sesión.
/// Estado de la pestaña Quincenas: lista y planilla abierta.
final planillaActualProvider = AsyncNotifierProvider.autoDispose<PlanillaActual, DatosPlanilla>(
  PlanillaActual.new,
  // Sin reintentos automáticos: un error se muestra y la persona decide si reintenta.
  retry: (_, _) => null,
);

/// Notificador de la planilla abierta: carga, genera, recalcula y cierra.
class PlanillaActual extends AsyncNotifier<DatosPlanilla> {
  PlanillaApi get _api => ref.read(planillaApiProvider);

  /// Tipo de planilla que maneja (`quincena`); el del XIII mes lo cambia.
  String get tipo => 'quincena';

  /// Además de `autoDispose`, se vuelve a pedir si cambia la persona con sesión.
  @override
  Future<DatosPlanilla> build() {
    ref.watch(sesionProvider.select((sesion) => sesion.value?.id));
    return _cargar();
  }

  /// Abre el borrador si hay uno; si no, la más reciente (la API las entrega recientes primero).
  Future<DatosPlanilla> _cargar() async {
    final lista = await _api.listar(tipo);
    if (lista.isEmpty) return const DatosPlanilla(lista: [], abierta: null);
    final elegida = lista.where((p) => !p.cerrada).firstOrNull ?? lista.first;
    return DatosPlanilla(lista: lista, abierta: await _api.detalle(elegida.id));
  }

  /// Vuelve a pedir todo; el error queda en el estado para mostrarlo con "Reintentar".
  Future<void> recargar() async {
    state = const AsyncLoading<DatosPlanilla>();
    state = await AsyncValue.guard(_cargar);
  }

  /// Abre otra de las quincenas ya generadas.
  Future<void> abrir(int id) async {
    final datos = state.requireValue;
    final detalle = await _api.detalle(id);
    state = AsyncData(DatosPlanilla(lista: datos.lista, abierta: detalle));
  }

  /// Genera la quincena y la abre; lanza `ErrorApi` si la API la rechaza.
  Future<void> generar(int anio, int mes, String mitad) async {
    final detalle = await _api.generarQuincena(anio, mes, mitad);
    _mostrar(detalle, esNueva: true);
  }

  /// Recalcula la planilla abierta; lanza `ErrorApi` si la API lo rechaza.
  Future<void> recalcular() async => _mostrar(await _api.recalcular(state.requireValue.abierta!.id));

  /// Cierra la planilla abierta; lanza `ErrorApi` si la API lo rechaza.
  Future<void> cerrar() async => _mostrar(await _api.cerrar(state.requireValue.abierta!.id));

  /// Pide de nuevo la planilla abierta (tras cambiar un bono, sus totales cambian).
  Future<void> recargarAbierta() async {
    final abierta = state.requireValue.abierta;
    if (abierta != null) _mostrar(await _api.detalle(abierta.id));
  }

  void _mostrar(PlanillaDetalle detalle, {bool esNueva = false}) {
    final datos = state.requireValue;
    final lista = [
      if (esNueva) detalle.resumen,
      for (final p in datos.lista)
        if (p.id != detalle.id) p else if (!esNueva) detalle.resumen,
    ];
    state = AsyncData(DatosPlanilla(lista: lista, abierta: detalle));
  }
}

/// Estado de la pestaña XIII mes: las partidas generadas y la abierta.
final decimoActualProvider = AsyncNotifierProvider.autoDispose<DecimoActual, DatosPlanilla>(
  DecimoActual.new,
  retry: (_, _) => null,
);

/// Igual que la quincena, pero de tipo `decimo` y se genera por año y partida.
class DecimoActual extends PlanillaActual {
  @override
  String get tipo => 'decimo';

  /// Genera la partida (1, 2 o 3) y la abre; lanza `ErrorApi` si la API la rechaza.
  Future<void> generarPartida(int anio, int partida) async =>
      _mostrar(await _api.generarDecimo(anio, partida), esNueva: true);
}
