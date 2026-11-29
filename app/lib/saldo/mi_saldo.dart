// Patrón Estado observable (Riverpod): guarda el saldo de la persona con sesión y avisa a la pantalla cuando cambia.

import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../auth/sesion.dart';
import 'saldo_api.dart';

/// `autoDispose`: al salir de Inicio el saldo se descarta; al volver se pide de nuevo y refleja lo enviado o cancelado.
final miSaldoProvider = AsyncNotifierProvider.autoDispose<MiSaldo, DetalleSaldo>(
  MiSaldo.new,
  // Sin reintentos automáticos: un error se muestra y la persona decide si reintenta.
  retry: (_, _) => null,
);

class MiSaldo extends AsyncNotifier<DetalleSaldo> {
  /// Además de `autoDispose`, se vuelve a pedir si cambia la persona con sesión.
  @override
  Future<DetalleSaldo> build() {
    ref.watch(sesionProvider.select((sesion) => sesion.value?.id));
    return ref.read(saldoApiProvider).mio();
  }

  /// Vuelve a pedir el saldo a la API (tras enviar una solicitud o al pulsar Reintentar).
  Future<void> recargar() async {
    state = await AsyncValue.guard(() => ref.read(saldoApiProvider).mio());
  }
}
