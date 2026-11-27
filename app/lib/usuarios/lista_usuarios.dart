// Patrón Estado observable (Riverpod): guarda la página actual de usuarios y avisa a la pantalla cuando cambia.

import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../auth/sesion.dart';
import 'usuarios_api.dart';

/// Cantidad de filas por página al abrir la pantalla de usuarios.
const int usuariosPorPaginaPorDefecto = 20;

/// `autoDispose`: al salir de la pantalla la lista se descarta, así no sobrevive a un cierre de sesión.
final listaUsuariosProvider = AsyncNotifierProvider.autoDispose<ListaUsuarios, PaginaUsuarios>(
  ListaUsuarios.new,
  // Sin reintentos automáticos: un error se muestra y la persona decide si reintenta.
  retry: (_, _) => null,
);

class ListaUsuarios extends AsyncNotifier<PaginaUsuarios> {
  int _pagina = 1;
  int _porPagina = usuariosPorPaginaPorDefecto;

  /// Además de `autoDispose`, se vuelve a pedir si cambia el id de la persona con sesión (cambio de usuario).
  @override
  Future<PaginaUsuarios> build() {
    ref.watch(sesionProvider.select((sesion) => sesion.value?.id));
    _pagina = 1;
    _porPagina = usuariosPorPaginaPorDefecto;
    return ref.read(usuariosApiProvider).listar(pagina: _pagina, porPagina: _porPagina);
  }

  /// Vuelve a pedir la página actual a la API. Se llama después de cada acción para mostrar el estado real.
  Future<void> recargar() async {
    state = await AsyncValue.guard(
      () => ref.read(usuariosApiProvider).listar(pagina: _pagina, porPagina: _porPagina),
    );
  }

  /// Cambia a otra página (1 en adelante) y la carga desde la API.
  Future<void> irAPagina(int nuevaPagina) async {
    if (nuevaPagina < 1) return;
    _pagina = nuevaPagina;
    await recargar();
  }

  /// Cambia la cantidad de filas por página y vuelve a la página 1.
  Future<void> cambiarPorPagina(int nuevoPorPagina) async {
    if (nuevoPorPagina == _porPagina) return;
    _porPagina = nuevoPorPagina;
    _pagina = 1;
    await recargar();
  }
}
