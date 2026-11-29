// Pruebas de las fechas puras del calendario: semanas de domingo a sábado, cambio de mes y títulos.

import 'package:app/calendario/fechas_calendario.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
  test('marzo_2027_va_del_28_feb_al_3_abr', () {
    final dias = diasDelMes(DateTime(2027, 3, 15));
    expect(dias, hasLength(35));
    expect(dias.first, DateTime(2027, 2, 28));
    expect(dias.last, DateTime(2027, 4, 3));
  });

  test('febrero_2026_tiene_4_semanas', () {
    final dias = diasDelMes(DateTime(2026, 2, 10));
    expect(dias, hasLength(28));
    expect(dias.first, DateTime(2026, 2, 1));
    expect(dias.last, DateTime(2026, 2, 28));
  });

  test('mayo_2027_tiene_6_semanas', () {
    final dias = diasDelMes(DateTime(2027, 5, 1));
    expect(dias, hasLength(42));
    expect(dias.first, DateTime(2027, 4, 25));
    expect(dias.last, DateTime(2027, 6, 5));
  });

  test('los_dias_no_llevan_hora_y_todos_son_consecutivos', () {
    final dias = diasDelMes(DateTime(2027, 3, 15, 23, 59));
    for (var i = 0; i < dias.length; i++) {
      expect(dias[i].hour, 0);
      expect(dias[i].minute, 0);
      if (i > 0) expect(dias[i], DateTime(dias[i - 1].year, dias[i - 1].month, dias[i - 1].day + 1));
    }
  });

  test('mes_siguiente_de_enero_31_es_febrero', () {
    expect(mesSiguiente(DateTime(2027, 1, 31)), DateTime(2027, 2, 1));
  });

  test('mes_anterior_de_marzo_31_es_febrero', () {
    expect(mesAnterior(DateTime(2027, 3, 31)), DateTime(2027, 2, 1));
  });

  test('diciembre_pasa_a_enero', () {
    expect(mesSiguiente(DateTime(2026, 12, 15)), DateTime(2027, 1, 1));
    expect(mesAnterior(DateTime(2027, 1, 20)), DateTime(2026, 12, 1));
  });

  test('semana_va_de_domingo_a_sabado', () {
    final semana = diasDeLaSemana(DateTime(2027, 3, 3, 14, 30)); // miércoles
    expect(semana, hasLength(7));
    expect(semana.first, DateTime(2027, 2, 28));
    expect(semana.last, DateTime(2027, 3, 6));
  });

  test('semana_que_cruza_el_anio', () {
    final semana = diasDeLaSemana(DateTime(2027, 1, 1)); // viernes
    expect(semana.first, DateTime(2026, 12, 27));
    expect(semana.last, DateTime(2027, 1, 2));
  });

  test('un_domingo_abre_su_propia_semana', () {
    expect(diasDeLaSemana(DateTime(2027, 3, 7)).first, DateTime(2027, 3, 7));
  });

  test('titulo_de_mes', () {
    expect(tituloDeMes(DateTime(2027, 3, 31)), 'Marzo 2027');
    expect(tituloDeMes(DateTime(2026, 12, 1)), 'Diciembre 2026');
  });

  test('titulo_de_semana_entre_dos_meses', () {
    expect(tituloDeSemana(DateTime(2027, 3, 3)), '28 feb – 6 mar 2027');
  });

  test('titulo_de_semana_del_mismo_mes', () {
    expect(tituloDeSemana(DateTime(2027, 3, 10)), '7 – 13 mar 2027');
  });

  test('titulo_de_semana_que_cruza_el_anio', () {
    expect(tituloDeSemana(DateTime(2027, 1, 1)), '27 dic 2026 – 2 ene 2027');
  });
}
