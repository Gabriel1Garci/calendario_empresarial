// Patrón Estado observable (Riverpod) con clave de caché: un provider por rango y departamento. La clave lleva
// las fechas sin hora, así el mismo rango no se pide dos veces y la respuesta de un mes nunca se pinta en otro.

import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../auth/sesion.dart';
import 'calendario_api.dart';
import 'fechas_calendario.dart';

/// Qué se pide al calendario: rango de fechas y, para RRHH y Gerencia, un departamento (null = toda la empresa).
typedef ClaveCalendario = ({DateTime desde, DateTime hasta, int? departamentoId});

/// Arma la clave con las fechas normalizadas (`soloFecha`); dos claves del mismo día son iguales aunque difiera la hora.
ClaveCalendario claveDeCalendario(DateTime desde, DateTime hasta, {int? departamentoId}) =>
    (desde: soloFecha(desde), hasta: soloFecha(hasta), departamentoId: departamentoId);

/// `autoDispose`: al cambiar de mes el anterior se descarta, y si llega tarde su respuesta ya no tiene a quién pintar.
final calendarioDelEquipoProvider = FutureProvider.autoDispose.family<CalendarioEquipo, ClaveCalendario>(
  (ref, clave) {
    // Se vuelve a pedir si cambia la persona con sesión (y con ella su alcance).
    ref.watch(sesionProvider.select((sesion) => sesion.value?.id));
    return ref.read(calendarioApiProvider).consultar(clave.desde, clave.hasta, departamentoId: clave.departamentoId);
  },
  // Sin reintentos automáticos: un error se muestra y la persona decide si reintenta.
  retry: (_, _) => null,
);

/// Al entrar a una pantalla con calendario: si el rango ya estaba en memoria (la pantalla de la que se sale lo seguía
/// escuchando durante la transición, y `autoDispose` no lo había soltado), se pide de nuevo tras el primer cuadro para
/// no mostrar datos viejos. Si no estaba, la propia pantalla ya lo pidió y no se pide dos veces.
void refrescarSiYaEstabaEnMemoria(WidgetRef ref, ClaveCalendario clave, {required bool Function() sigueMontada}) {
  if (!ref.read(calendarioDelEquipoProvider(clave).exists)) return;
  WidgetsBinding.instance.addPostFrameCallback((_) {
    if (sigueMontada()) ref.invalidate(calendarioDelEquipoProvider(clave));
  });
}
