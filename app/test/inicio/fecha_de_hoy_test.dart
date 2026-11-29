// Pruebas de la línea de fecha del encabezado de Inicio (hora de Panamá, UTC−5 fijo).

import 'package:flutter_test/flutter_test.dart';

import 'package:app/inicio/fecha_de_hoy.dart';

void main() {
  test('muestra el día de Panamá en español y en mayúsculas', () {
    expect(encabezadoDeFecha(DateTime.utc(2026, 11, 28, 15)), 'PANAMÁ, SÁBADO 28 DE NOVIEMBRE DE 2026');
  });

  test('de madrugada en UTC todavía es el día anterior en Panamá', () {
    expect(encabezadoDeFecha(DateTime.utc(2026, 11, 29, 3)), 'PANAMÁ, SÁBADO 28 DE NOVIEMBRE DE 2026');
  });

  test('a las 05:00 UTC ya es el día nuevo en Panamá', () {
    expect(encabezadoDeFecha(DateTime.utc(2026, 11, 29, 5)), 'PANAMÁ, DOMINGO 29 DE NOVIEMBRE DE 2026');
  });

  test('el cambio de día UTC a Panamá también cambia el mes y el año', () {
    expect(encabezadoDeFecha(DateTime.utc(2027, 1, 1, 2)), 'PANAMÁ, JUEVES 31 DE DICIEMBRE DE 2026');
  });

  test('acento de miércoles', () {
    expect(encabezadoDeFecha(DateTime.utc(2026, 3, 4, 12)), 'PANAMÁ, MIÉRCOLES 4 DE MARZO DE 2026');
  });
}
