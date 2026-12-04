// Patrón Plantilla (Template Method) sobre Riverpod: el esqueleto común de una bandeja de pendientes (pedir al
// entrar, volver a pedir si cambia la sesión, recargar tras una decisión); cada bandeja solo dice QUÉ pedir.

import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../auth/sesion.dart';

abstract class BandejaBase<T> extends AsyncNotifier<List<T>> {
  /// Pide la lista a la API; `esRrhh` dice qué bandeja corresponde al rol de la sesión.
  Future<List<T>> pedir({required bool esRrhh});

  /// `true` si quien tiene la sesión es de RRHH (aprobación final); si no, es la bandeja de supervisor.
  bool get _esRrhh => ref.read(sesionProvider).value?.rol == 'rrhh';

  /// Además de `autoDispose`, se vuelve a pedir si cambia la persona con sesión (y con ella su rol).
  @override
  Future<List<T>> build() {
    ref.watch(sesionProvider.select((sesion) => sesion.value?.id));
    return pedir(esRrhh: _esRrhh);
  }

  /// Vuelve a pedir la bandeja a la API. Se llama después de cada decisión para mostrar el estado real.
  Future<void> recargar() async {
    state = await AsyncValue.guard(() => pedir(esRrhh: _esRrhh));
  }
}

/// Cantidad pendiente para el rótulo de una pestaña; `null` mientras carga o si falló.
int? cantidadPendiente(AsyncValue<List<Object?>> estado) =>
    estado.isLoading || estado.hasError ? null : estado.value?.length;
