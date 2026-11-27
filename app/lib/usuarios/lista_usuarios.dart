// Patrón Estado observable (Riverpod): guarda la lista de usuarios y avisa a la pantalla cuando cambia.

import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../auth/sesion.dart';
import 'usuarios_api.dart';

/// `autoDispose`: al salir de la pantalla la lista se descarta, así no sobrevive a un cierre de sesión.
final listaUsuariosProvider = AsyncNotifierProvider.autoDispose<ListaUsuarios, List<UsuarioAdmin>>(
  ListaUsuarios.new,
  // Sin reintentos automáticos: un error se muestra y la persona decide si reintenta.
  retry: (_, _) => null,
);

class ListaUsuarios extends AsyncNotifier<List<UsuarioAdmin>> {
  /// Además de `autoDispose`, se vuelve a pedir si cambia el id de la persona con sesión (cambio de usuario).
  @override
  Future<List<UsuarioAdmin>> build() {
    ref.watch(sesionProvider.select((sesion) => sesion.value?.id));
    return ref.read(usuariosApiProvider).listar();
  }

  /// Vuelve a pedir la lista a la API. Se llama después de cada acción para mostrar el estado real.
  Future<void> recargar() async {
    state = await AsyncValue.guard(() => ref.read(usuariosApiProvider).listar());
  }
}
