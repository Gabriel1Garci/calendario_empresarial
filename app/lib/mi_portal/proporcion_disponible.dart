// Función pura: qué parte de lo ganado sigue disponible; alimenta la barra de progreso de la tarjeta Disponibles.

import '../saldo/saldo_api.dart';

/// Disponibles / (acumulados + ajustes), acotado entre 0 y 1. Devuelve `null` si no hay base
/// sobre la que calcular (denominador cero o negativo): entonces no se dibuja la barra.
double? proporcionDisponible(SaldoDias saldo) {
  final base = (double.tryParse(saldo.acumulados) ?? 0) + (double.tryParse(saldo.ajustes) ?? 0);
  if (base <= 0) return null;
  final disponibles = double.tryParse(saldo.disponibles) ?? 0;
  return (disponibles / base).clamp(0.0, 1.0);
}
