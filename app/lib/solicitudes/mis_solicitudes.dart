// Patrón Estado observable (Riverpod): guarda las solicitudes de la persona y avisa a la pantalla cuando cambian.

import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../auth/sesion.dart';
import 'solicitudes_api.dart';

/// `autoDispose`: al salir de la pantalla la lista se descarta, así no sobrevive a un cierre de sesión.
final misSolicitudesProvider = AsyncNotifierProvider.autoDispose<MisSolicitudes, List<Solicitud>>(
  MisSolicitudes.new,
  // Sin reintentos automáticos: un error se muestra y la persona decide si reintenta.
  retry: (_, _) => null,
);

class MisSolicitudes extends AsyncNotifier<List<Solicitud>> {
  /// Además de `autoDispose`, se vuelve a pedir si cambia la persona con sesión.
  @override
  Future<List<Solicitud>> build() {
    ref.watch(sesionProvider.select((sesion) => sesion.value?.id));
    return ref.read(solicitudesApiProvider).mias();
  }

  /// Vuelve a pedir la lista a la API. Se llama después de cada acción para mostrar el estado real.
  Future<void> recargar() async {
    state = await AsyncValue.guard(() => ref.read(solicitudesApiProvider).mias());
  }
}
