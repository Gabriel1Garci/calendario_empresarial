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

  test('formula_del_decimo_usa_el_total_que_trae_la_api_y_sin_el_no_se_inventa', () {
    final json = reciboDecimoJson();
    expect(ModeloRecibo.desde(reciboDe(json)).formulaDecimo, 'XIII mes = B/. 3200.00 ÷ 12 = B/. 266.67');

    final lineas = (json['lineas'] as List).cast<Map<String, Object?>>();
    final sinCantidad = {
      ...json,
      'lineas': [
        for (final l in lineas) l['clase'] == 'decimo' ? {...l, 'cantidad': null} : l,
      ],
    };
    final modelo = ModeloRecibo.desde(reciboDe(sinCantidad));
    expect(modelo.formulaDecimo, isNull);
    expect(modelo.textos.any((t) => t.startsWith('XIII mes =')), isFalse);
  });

  test('el_recibo_no_suma_deducciones_ni_muestra_registros_sin_origen', () {
    final modelo = ModeloRecibo.desde(reciboDe(reciboCerradoJson()));
    expect(modelo.textos, isNot(contains('Total deducciones')));
    expect(modelo.textos, containsAll(['Seguro social', 'Seguro educativo', 'Impuesto sobre la renta']));
    expect(modelo.textos, contains('1 registro'));
    expect(modelo.textos.where((t) => t.contains('registro')), hasLength(1));
  });
}
