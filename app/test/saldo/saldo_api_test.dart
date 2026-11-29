// Pruebas de las piezas puras del saldo: el texto de la advertencia, el cálculo del aviso y el conteo de días.

import 'package:flutter_test/flutter_test.dart';

import 'package:app/saldo/saldo_api.dart';

void main() {
  test('texto_de_la_advertencia', () {
    const aviso = AvisoSaldo(saldoActual: 8, diasSolicitados: 15, saldoResultante: -7, negativo: true);
    // El signo menos es el tipográfico (U+2212), no el guion.
    expect(aviso.texto, 'Saldo actual: 8. Solicita: 15. Quedaría en −7.');
  });

  test('calcular_redondea_hacia_abajo_como_la_api', () {
    final aviso = AvisoSaldo.calcular(8.64, 15);
    expect(aviso.saldoActual, 8);
    expect(aviso.saldoResultante, -7);
    expect(aviso.negativo, isTrue);
    expect(AvisoSaldo.calcular(15, 15).negativo, isFalse);
    expect(AvisoSaldo.calcular(-0.5, 1).saldoResultante, -2);
  });

  test('fromJson_lee_el_aviso_de_la_api', () {
    final aviso = AvisoSaldo.fromJson({
      'saldo_actual': 8,
      'dias_solicitados': 15,
      'saldo_resultante': -7,
      'negativo': true,
    });
    expect(aviso.texto, 'Saldo actual: 8. Solicita: 15. Quedaría en −7.');
  });

  test('decimales_aceptan_texto_o_numero', () {
    final saldo = SaldoDias.fromJson({
      'acumulados': '30',
      'tomados': 7,
      'en_tramite': 0.5,
      'ajustes': '-2.5',
      'disponibles': '8.64',
      'disponibles_enteros': 8,
    });
    expect(saldo.acumulados, '30');
    expect(saldo.tomados, '7');
    expect(saldo.enTramite, '0.5');
    expect(saldo.disponibles, '8.64');
    expect(saldo.disponiblesEnteros, 8);
  });

  test('dias_calendario_cuenta_ambos_extremos_sin_errores_por_cambio_de_hora', () {
    expect(diasCalendario(DateTime(2027, 3, 1), DateTime(2027, 3, 7)), 7);
    expect(diasCalendario(DateTime(2027, 3, 1), DateTime(2027, 3, 1)), 1);
    // Cruza el cambio de hora de marzo en un huso con horario de verano.
    expect(diasCalendario(DateTime(2027, 3, 13), DateTime(2027, 3, 15)), 3);
    expect(diasCalendario(DateTime(2027, 10, 30), DateTime(2027, 11, 2)), 4);
  });

  test('texto_de_dias_quita_ceros_sobrantes', () {
    expect(textoDeDias(8.64), '8.64');
    expect(textoDeDias(7.5), '7.5');
    expect(textoDeDias(22), '22');
    expect(textoDeDias(-5), '−5');
  });
}
