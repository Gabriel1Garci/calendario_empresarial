// Patrón Estado observable (Riverpod): guarda el historial de incidencias de la persona (y, para el supervisor,
// las de su departamento) y avisa a la pantalla cuando cambian.

import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../auth/sesion.dart';
import 'incidencias_api.dart';

/// `autoDispose`: al salir de la pantalla la lista se descarta, así no sobrevive a un cierre de sesión.
final misIncidenciasProvider = AsyncNotifierProvider.autoDispose<MisIncidencias, List<Incidencia>>(
  MisIncidencias.new,
  // Sin reintentos automáticos: un error se muestra y la persona decide si reintenta.
  retry: (_, _) => null,
);

class MisIncidencias extends AsyncNotifier<List<Incidencia>> {
  /// Además de `autoDispose`, se vuelve a pedir si cambia la persona con sesión.
  @override
  Future<List<Incidencia>> build() {
    ref.watch(sesionProvider.select((sesion) => sesion.value?.id));
    return ref.read(incidenciasApiProvider).mias();
  }

  /// Vuelve a pedir la lista a la API. Se llama después de registrar algo para mostrar el estado real.
  Future<void> recargar() async {
    state = await AsyncValue.guard(() => ref.read(incidenciasApiProvider).mias());
  }
}

/// Incidencias del departamento del supervisor. Es aparte para que, si falla, el resto de la pantalla siga igual.
final incidenciasDelDepartamentoProvider = FutureProvider.autoDispose<List<Incidencia>>((ref) {
  ref.watch(sesionProvider.select((sesion) => sesion.value?.id));
  return ref.read(incidenciasApiProvider).delDepartamento();
}, retry: (_, _) => null);
