// Patrón Estado observable (Riverpod): guarda la página actual de empleados (con su búsqueda) y avisa a la pantalla cuando cambia.

import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../auth/sesion.dart';
import 'empleados_api.dart';

/// Cantidad de filas por página al abrir la pantalla de empleados.
const int empleadosPorPaginaPorDefecto = 20;

/// `autoDispose`: al salir de la pantalla la lista se descarta, así no sobrevive a un cierre de sesión.
final listaEmpleadosProvider = AsyncNotifierProvider.autoDispose<ListaEmpleados, PaginaEmpleados>(
  ListaEmpleados.new,
  // Sin reintentos automáticos: un error se muestra y la persona decide si reintenta.
  retry: (_, _) => null,
);

class ListaEmpleados extends AsyncNotifier<PaginaEmpleados> {
  int _pagina = 1;
  int _porPagina = empleadosPorPaginaPorDefecto;
  String _busqueda = '';

  /// Texto de la última búsqueda; la pantalla lo usa para no borrarlo al recargar.
  String get busqueda => _busqueda;

  /// Además de `autoDispose`, se vuelve a pedir si cambia el id de la persona con sesión.
  @override
  Future<PaginaEmpleados> build() {
    ref.watch(sesionProvider.select((sesion) => sesion.value?.id));
    _pagina = 1;
    _porPagina = empleadosPorPaginaPorDefecto;
    _busqueda = '';
    return _pedir();
  }

  Future<PaginaEmpleados> _pedir() =>
      ref.read(empleadosApiProvider).listar(pagina: _pagina, porPagina: _porPagina, buscar: _busqueda);

  /// Vuelve a pedir la página actual a la API. Se llama después de cada acción para mostrar el estado real.
  Future<void> recargar() async {
    state = await AsyncValue.guard(_pedir);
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

  /// Filtra por nombre, apellido o cédula y vuelve a la página 1.
  Future<void> buscar(String texto) async {
    _busqueda = texto.trim();
    _pagina = 1;
    await recargar();
  }
}
