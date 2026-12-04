// Pruebas de la conversión entre fracción de la API ("0.0975") y porcentaje de la pantalla ("9.75") sin `double`.

import 'package:flutter_test/flutter_test.dart';

import 'package:app/catalogos/porcentajes.dart';

void main() {
  test('fraccion_a_porcentaje', () {
    expect(fraccionAPorcentaje('0.0975'), '9.75');
    expect(fraccionAPorcentaje('0.15'), '15');
    expect(fraccionAPorcentaje('0.0725'), '7.25');
    expect(fraccionAPorcentaje('0'), '0');
    expect(fraccionAPorcentaje('1'), '100');
    expect(fraccionAPorcentaje('0.0001'), '0.01');
  });

  test('porcentaje_a_fraccion', () {
    expect(porcentajeAFraccion('9.75'), '0.0975');
    expect(porcentajeAFraccion('15'), '0.15');
    expect(porcentajeAFraccion(' 7,25 '), '0.0725');
    expect(porcentajeAFraccion('0'), '0');
    expect(porcentajeAFraccion('100'), '1');
    expect(porcentajeAFraccion('0.01'), '0.0001');
    expect(porcentajeAFraccion('.5'), '0.005');
  });

  test('porcentaje_invalido_da_null', () {
    for (final texto in ['', 'abc', '1.2.3', '-5', '5%', '.', ' ']) {
      expect(porcentajeAFraccion(texto), isNull, reason: texto);
    }
  });

  test('no_pierde_precision_donde_double_si', () {
    // 0.07 * 100 en double da 7.000000000000001.
    expect(fraccionAPorcentaje('0.07'), '7');
    expect(porcentajeAFraccion('1.1'), '0.011');
  });
}
