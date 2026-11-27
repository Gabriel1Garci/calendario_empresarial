// Patrón Estado observable (Riverpod): guarda la lista de usuarios y avisa a la pantalla cuando cambia.

import 'package:flutter_riverpod/flutter_riverpod.dart';

import 'usuarios_api.dart';

final listaUsuariosProvider = AsyncNotifierProvider<ListaUsuarios, List<UsuarioAdmin>>(
  ListaUsuarios.new,
  // Sin reintentos automáticos: un error se muestra y la persona decide si reintenta.
  retry: (_, _) => null,
);

class ListaUsuarios extends AsyncNotifier<List<UsuarioAdmin>> {
  @override
  Future<List<UsuarioAdmin>> build() => ref.read(usuariosApiProvider).listar();

  /// Vuelve a pedir la lista a la API. Se llama después de cada acción para mostrar el estado real.
  Future<void> recargar() async {
    state = await AsyncValue.guard(() => ref.read(usuariosApiProvider).listar());
  }
}
