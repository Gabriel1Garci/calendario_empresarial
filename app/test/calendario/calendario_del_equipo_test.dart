// Pruebas de la clave del provider del calendario: fechas sin hora, para no repetir peticiones del mismo rango.

import 'package:flutter_test/flutter_test.dart';

import 'package:app/calendario/calendario_del_equipo.dart';

void main() {
  test('la_clave_ignora_la_hora', () {
    final a = claveDeCalendario(DateTime(2027, 2, 28, 15, 30), DateTime(2027, 4, 3, 23, 59));
    final b = claveDeCalendario(DateTime(2027, 2, 28), DateTime(2027, 4, 3));
    expect(a, b);
    expect(a.hashCode, b.hashCode);
  });

  test('el_departamento_distingue_la_clave', () {
    final todos = claveDeCalendario(DateTime(2027, 2, 28), DateTime(2027, 4, 3));
    final ventas = claveDeCalendario(DateTime(2027, 2, 28), DateTime(2027, 4, 3), departamentoId: 2);
    expect(todos, isNot(ventas));
  });
}
