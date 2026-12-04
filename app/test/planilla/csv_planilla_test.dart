// Pruebas del CSV de la planilla (función pura): escape de fórmulas y comas, BOM y columnas por clase.

import 'package:flutter_test/flutter_test.dart';

import 'package:app/planilla/csv_planilla.dart';
import 'package:app/planilla/planilla_api.dart';

import 'apoyo_planilla.dart';

PlanillaDetalle _planilla(List<Map<String, Object?>> recibos) =>
    PlanillaDetalle.fromJson(detalleJson(recibos: recibos));

void main() {
  test('csv_escapa_formulas_y_comas', () {
    final csv = csvDePlanilla(
      _planilla([
        reciboResumenJson(nombre: '=SUMA(A1)', departamento: 'Pérez, Ana'),
        reciboResumenJson(id: 13, nombre: '@cmd', departamento: '+1', cedula: '-5', advertencias: const ['a', 'b']),
        reciboResumenJson(id: 14, nombre: 'Dice "hola"', departamento: null, neto: '-10.00'),
      ]),
    );

    expect(csv.startsWith('﻿'), isTrue);
    expect(csv, contains("'=SUMA(A1)"));
    expect(csv, contains('"Pérez, Ana"'));
    expect(csv, contains("'@cmd"));
    expect(csv, contains("'+1"));
    expect(csv, contains("'-5"));
    expect(csv, contains('"Dice ""hola"""'));
    // Un monto negativo no es texto: no lleva apóstrofo.
    expect(csv, contains(',-10.00,'));
    expect(csv, contains('a; b'));
  });

  test('csv_columnas_en_el_orden_de_clase_y_solo_las_que_aparecen', () {
    final csv = csvDePlanilla(_planilla([reciboResumenJson()]));
    final lineas = csv.substring(1).trim().split('\r\n');

    expect(
      lineas.first,
      'Cedula,Nombre,Departamento,Salario,Dias,Salario ordinario,Vacaciones,CSS,Seguro educativo,ISR,'
      'Ingresos,Descuentos,Deducciones,Neto,Estado,Advertencias',
    );
    expect(
      lineas[1],
      '8-123-456,Ana Pérez,Operaciones,880.00,11.00,320.00,120.00,42.90,5.50,2.54,440.00,0.00,50.94,389.06,Borrador,',
    );
  });

  test('csv_deja_vacia_la_clase_que_una_persona_no_tiene', () {
    final csv = csvDePlanilla(
      _planilla([
        reciboResumenJson(conceptos: const {'salario_ordinario': '320.00'}),
        reciboResumenJson(id: 13, salario: null, conceptos: const {'bonos': '50.00'}),
      ]),
    );
    final lineas = csv.substring(1).trim().split('\r\n');

    expect(lineas.first, contains('Salario ordinario,Bonos,Ingresos'));
    expect(lineas[1], contains(',11.00,320.00,,440.00,'));
    expect(lineas[2], contains('Operaciones,,11.00,,50.00,440.00,'));
  });

  test('csv_de_xiii_usa_la_columna_xiii_mes', () {
    final csv = csvDePlanilla(
      _planilla([
        reciboResumenJson(conceptos: const {'decimo': '100.00', 'css': '7.25'}),
      ]),
    );

    expect(csv, contains('CSS,XIII mes,Ingresos'));
  });

  test('csv_separa_ajustes_a_favor_y_en_contra_sin_compensarlos', () {
    final csv = csvDePlanilla(
      _planilla([
        reciboResumenJson(conceptos: const {'bonos': '10.00', 'ajuste_ingreso': '15.00', 'ajuste_descuento': '40.00'}),
      ]),
    );
    final lineas = csv.substring(1).trim().split('\r\n');

    expect(lineas.first, contains('Bonos,Ajustes a favor,Ajustes en contra,Ingresos'));
    expect(lineas[1], contains(',10.00,15.00,40.00,'));
  });
}
