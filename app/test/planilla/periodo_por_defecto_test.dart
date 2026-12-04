// Pruebas de la quincena propuesta por defecto: siempre una ya terminada.

import 'package:flutter_test/flutter_test.dart';
import 'package:app/planilla/periodo_por_defecto.dart';

void main() {
  test('despues_del_15_propone_la_primera_del_mes_actual', () {
    expect(ultimaQuincenaTerminada(DateTime(2026, 12, 16)), (anio: 2026, mes: 12, mitad: 'primera'));
    expect(ultimaQuincenaTerminada(DateTime(2026, 12, 31)), (anio: 2026, mes: 12, mitad: 'primera'));
  });

  test('hasta_el_15_propone_la_segunda_del_mes_anterior', () {
    expect(ultimaQuincenaTerminada(DateTime(2026, 12, 4)), (anio: 2026, mes: 11, mitad: 'segunda'));
    expect(ultimaQuincenaTerminada(DateTime(2026, 12, 15)), (anio: 2026, mes: 11, mitad: 'segunda'));
  });

  test('en_enero_hasta_el_15_propone_diciembre_del_anio_anterior', () {
    expect(ultimaQuincenaTerminada(DateTime(2027, 1, 10)), (anio: 2026, mes: 12, mitad: 'segunda'));
    expect(ultimaQuincenaTerminada(DateTime(2027, 1, 20)), (anio: 2027, mes: 1, mitad: 'primera'));
  });
}
