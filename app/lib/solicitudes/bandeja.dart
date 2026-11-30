// Patrón Estado observable (Riverpod): guarda las solicitudes por decidir y avisa a la pantalla cuando cambian.

import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../tema/bandeja_base.dart';
import 'solicitudes_api.dart';

/// `autoDispose`: al salir de la pantalla la bandeja se descarta, así no sobrevive a un cierre de sesión.
final bandejaProvider = AsyncNotifierProvider.autoDispose<Bandeja, List<Solicitud>>(
  Bandeja.new,
  // Sin reintentos automáticos: un error se muestra y la persona decide si reintenta.
  retry: (_, _) => null,
);

class Bandeja extends BandejaBase<Solicitud> {
  /// RRHH ve la bandeja de aprobación final; quien no es RRHH, la de su departamento como supervisor.
  @override
  Future<List<Solicitud>> pedir({required bool esRrhh}) {
    final api = ref.read(solicitudesApiProvider);
    return esRrhh ? api.bandejaRrhh() : api.bandejaSupervisor();
  }
}
