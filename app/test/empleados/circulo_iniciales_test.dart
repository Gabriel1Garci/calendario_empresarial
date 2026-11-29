// Pruebas de las iniciales que se muestran antes del nombre en la tabla de empleados.

import 'package:flutter_test/flutter_test.dart';

import 'package:app/empleados/circulo_iniciales.dart';

void main() {
  test('toma la inicial de las dos primeras palabras', () {
    expect(inicialesDe('Luis Pérez'), 'LP');
    expect(inicialesDe('maría de los Ángeles Gómez'), 'MD');
  });

  test('un solo nombre da una inicial y los espacios sobrantes no cuentan', () {
    expect(inicialesDe('  Sara  '), 'S');
    expect(inicialesDe(''), '');
  });
}
