// Patrón Estado observable (Riverpod): guarda el historial de horas extra de la persona y avisa a la pantalla
// cuando cambia.

import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../auth/sesion.dart';
import 'horas_extra_api.dart';

/// `autoDispose`: al salir de la pantalla la lista se descarta, así no sobrevive a un cierre de sesión.
final misHorasExtraProvider = AsyncNotifierProvider.autoDispose<MisHorasExtra, List<HorasExtra>>(
  MisHorasExtra.new,
  // Sin reintentos automáticos: un error se muestra y la persona decide si reintenta.
  retry: (_, _) => null,
);

class MisHorasExtra extends AsyncNotifier<List<HorasExtra>> {
  /// Además de `autoDispose`, se vuelve a pedir si cambia la persona con sesión.
  @override
  Future<List<HorasExtra>> build() {
    ref.watch(sesionProvider.select((sesion) => sesion.value?.id));
    return ref.read(horasExtraApiProvider).mias();
  }

  /// Vuelve a pedir la lista a la API. Se llama después de registrar algo para mostrar el estado real.
  Future<void> recargar() async {
    state = await AsyncValue.guard(() => ref.read(horasExtraApiProvider).mias());
  }
}
