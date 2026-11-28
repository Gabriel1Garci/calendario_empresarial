// Patrón Estado observable (Riverpod): guarda las solicitudes por decidir y avisa a la pantalla cuando cambian.

import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../auth/sesion.dart';
import 'solicitudes_api.dart';

/// `autoDispose`: al salir de la pantalla la bandeja se descarta, así no sobrevive a un cierre de sesión.
final bandejaProvider = AsyncNotifierProvider.autoDispose<Bandeja, List<Solicitud>>(
  Bandeja.new,
  // Sin reintentos automáticos: un error se muestra y la persona decide si reintenta.
  retry: (_, _) => null,
);

class Bandeja extends AsyncNotifier<List<Solicitud>> {
  /// Además de `autoDispose`, se vuelve a pedir si cambia la persona con sesión (y con ella su rol).
  @override
  Future<List<Solicitud>> build() {
    ref.watch(sesionProvider.select((sesion) => sesion.value?.id));
    return _pedir();
  }

  /// RRHH ve la bandeja de aprobación final; quien no es RRHH, la de su departamento como supervisor.
  Future<List<Solicitud>> _pedir() {
    final api = ref.read(solicitudesApiProvider);
    final rol = ref.read(sesionProvider).value?.rol;
    return rol == 'rrhh' ? api.bandejaRrhh() : api.bandejaSupervisor();
  }

  /// Vuelve a pedir la bandeja a la API. Se llama después de cada decisión para mostrar el estado real.
  Future<void> recargar() async {
    state = await AsyncValue.guard(_pedir);
  }
}
