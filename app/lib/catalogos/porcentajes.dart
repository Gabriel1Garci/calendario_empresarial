// Funciones puras: conversión entre la fracción que usa la API ("0.0975") y el porcentaje que ve la persona ("9.75").
// Se mueve el punto decimal sobre el texto: nunca se pasa por `double`, así no hay errores de redondeo.

/// "0.0975" -> "9.75". `null` si el texto no es un número válido.
String? fraccionAPorcentaje(String fraccion) => _moverPunto(fraccion, 2);

/// "9.75" -> "0.0975" (acepta coma decimal y espacios). `null` si el texto no es un número válido.
String? porcentajeAFraccion(String porcentaje) => _moverPunto(porcentaje, -2);

final _numero = RegExp(r'^(\d*)\.?(\d*)$');

String? _moverPunto(String texto, int lugares) {
  final m = _numero.firstMatch(texto.trim().replaceAll(',', '.'));
  if (m == null) return null;
  final entera = m.group(1)!;
  final decimal = m.group(2)!;
  if (entera.isEmpty && decimal.isEmpty) return null;

  var digitos = entera + decimal;
  var posicion = entera.length + lugares;
  if (posicion < 1) {
    digitos = '0' * (1 - posicion) + digitos;
    posicion = 1;
  } else if (posicion > digitos.length) {
    digitos = digitos + '0' * (posicion - digitos.length);
  }
  final parteEntera = digitos.substring(0, posicion).replaceFirst(RegExp(r'^0+(?=\d)'), '');
  final parteDecimal = digitos.substring(posicion).replaceFirst(RegExp(r'0+$'), '');
  return parteDecimal.isEmpty ? parteEntera : '$parteEntera.$parteDecimal';
}
