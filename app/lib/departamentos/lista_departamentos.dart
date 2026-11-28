// Patrón Estado observable (Riverpod): guarda la lista de departamentos y avisa a la pantalla cuando cambia.

import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../auth/sesion.dart';
import 'departamentos_api.dart';

/// `autoDispose`: al salir de la pantalla la lista se descarta, así no sobrevive a un cierre de sesión.
final listaDepartamentosProvider = AsyncNotifierProvider.autoDispose<ListaDepartamentos, List<Departamento>>(
  ListaDepartamentos.new,
  // Sin reintentos automáticos: un error se muestra y la persona decide si reintenta.
  retry: (_, _) => null,
);

class ListaDepartamentos extends AsyncNotifier<List<Departamento>> {
  /// Además de `autoDispose`, se vuelve a pedir si cambia la persona con sesión.
  @override
  Future<List<Departamento>> build() {
    ref.watch(sesionProvider.select((sesion) => sesion.value?.id));
    return ref.read(departamentosApiProvider).listar();
  }

  /// Vuelve a pedir la lista a la API. Se llama después de cada acción para mostrar el estado real.
  Future<void> recargar() async {
    state = await AsyncValue.guard(() => ref.read(departamentosApiProvider).listar());
  }
}
