// Pruebas del recibo en PDF: el modelo de documento (lo que se dibuja) y los bytes del archivo.

import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';

import 'package:app/recibos/modelo_recibo.dart';
import 'package:app/recibos/pdf_recibo.dart';

import 'apoyo_recibos.dart';

void main() {
  test('pdf_contiene_persona_totales_y_neto', () async {
    final recibo = reciboDe(reciboCerradoJson());
    final textos = ModeloRecibo.desde(recibo).textos;

    for (final esperado in [
      'Gestio Libre S.A.',
      'RUC 155-123-4567',
      '1–15 oct 2026',
      'Ana Pérez',
      '8-123-456',
      'Operaciones',
      '01/03/2024',
      'diurna',
      'Salario ordinario',
      'B/. 405.00',
      'Productividad',
      'B/. 50.00',
      'Ajuste de ausencia',
      'Ajuste de la quincena 16–30 sep 2026',
      'Tardanza',
      'Seguro social',
      'B/. 349.06',
      'Saldo de vacaciones: 12.5 días',
    ]) {
      expect(textos.any((t) => t.contains(esperado)), isTrue, reason: esperado);
    }

    final bytes = await pdfDeRecibo(recibo, fuente: fuenteDePrueba());
    expect(bytes, isNotEmpty);
    expect(ascii.decode(bytes.sublist(0, 4)), '%PDF');
  });

  test('pdf_de_decimo_lista_las_quincenas', () async {
    final recibo = reciboDe(reciboDecimoJson());
    final modelo = ModeloRecibo.desde(recibo);

    expect(modelo.quincenasDecimo, hasLength(8));
    expect(modelo.quincenasDecimo!.where((q) => q.estimado), hasLength(2));
    expect(modelo.textos, contains('Devengado por quincena'));
    expect(modelo.textos, contains('16–31 ago 2026'));
    expect(modelo.textos, contains('estimado'));
    expect(modelo.textos, contains('XIII mes = B/. 3200.00 ÷ 12 = B/. 266.67'));
    expect(
      modelo.textos,
      contains(
        'Las quincenas marcadas como estimado son anteriores al uso de Gestio y se calculan como salario/2 desde la '
        'fecha de ingreso.',
      ),
    );
    expect(modelo.textos, contains('B/. 247.34'));

    final bytes = await pdfDeRecibo(recibo, fuente: fuenteDePrueba());
    expect(ascii.decode(bytes.sublist(0, 4)), '%PDF');
  });

  test('sumar_montos_no_pierde_centavos', () {
    expect(sumarMontos(['0.10', '0.20']), '0.30');
    expect(sumarMontos(['1234.5', '0.55']), '1235.05');
    expect(sumarMontos(['abc']), isNull);
  });
}
