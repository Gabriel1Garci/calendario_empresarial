// Patrón Estado observable (Riverpod): guarda la página de eventos y los filtros elegidos (persona, tipo, desde,
// hasta). Cambiar un filtro vuelve a la página 1 y pide de nuevo; un error queda en el estado para "Reintentar".

import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../auth/sesion.dart';
import 'auditoria_api.dart';

/// `autoDispose`: al salir de la pantalla se descarta, así no sobrevive a un cierre de sesión.
final consultaAuditoriaProvider = AsyncNotifierProvider.autoDispose<ConsultaAuditoriaNotificador, PaginaAuditoria>(
  ConsultaAuditoriaNotificador.new,
  // Sin reintentos automáticos: un error se muestra y la persona decide si reintenta.
  retry: (_, _) => null,
);

/// Notificador de la consulta: filtros actuales, página actual y recarga.
class ConsultaAuditoriaNotificador extends AsyncNotifier<PaginaAuditoria> {
  int _pagina = 1;
  int? _personaId;
  String? _tipo;
  DateTime? _desde;
  DateTime? _hasta;

  /// Persona elegida (`null`: todas).
  int? get personaId => _personaId;

  /// Categoría elegida (`null`: todas).
  String? get tipo => _tipo;
  DateTime? get desde => _desde;
  DateTime? get hasta => _hasta;

  /// ¿Hay algún filtro puesto?
  bool get hayFiltros => _personaId != null || _tipo != null || _desde != null || _hasta != null;

  @override
  Future<PaginaAuditoria> build() {
    ref.watch(sesionProvider.select((sesion) => sesion.value?.id));
    return ref
        .read(auditoriaApiProvider)
        .eventos(pagina: _pagina, personaId: _personaId, desde: _desde, hasta: _hasta, tipo: _tipo);
  }

  /// Vuelve a pedir con los filtros actuales. `invalidateSelf` rehace `build` conservando el valor anterior, así la
  /// pantalla sigue mostrando la tabla (con una barra de progreso) hasta que llega la respuesta.
  Future<void> recargar() async {
    ref.invalidateSelf();
    try {
      await future;
    } catch (_) {
      // El error queda en el estado; la pantalla lo muestra con "Reintentar".
    }
  }

  /// Cambia de página sin tocar los filtros.
  Future<void> irAPagina(int pagina) {
    _pagina = pagina;
    return recargar();
  }

  Future<void> _cambiarFiltro(void Function() cambio) {
    cambio();
    _pagina = 1;
    return recargar();
  }

  /// Filtra por persona (`null`: todas).
  Future<void> elegirPersona(int? personaId) => _cambiarFiltro(() => _personaId = personaId);

  /// Filtra por categoría (`null`: todas).
  Future<void> elegirTipo(String? tipo) => _cambiarFiltro(() => _tipo = tipo);

  /// Filtra desde un día (`null`: sin límite).
  Future<void> elegirDesde(DateTime? desde) => _cambiarFiltro(() => _desde = desde);

  /// Filtra hasta un día (`null`: sin límite).
  Future<void> elegirHasta(DateTime? hasta) => _cambiarFiltro(() => _hasta = hasta);

  /// Quita todos los filtros.
  Future<void> limpiarFiltros() => _cambiarFiltro(() => _personaId = _tipo = _desde = _hasta = null);
}
