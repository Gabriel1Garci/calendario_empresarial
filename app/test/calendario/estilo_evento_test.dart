// Pruebas de los colores del calendario: distintos por tipo, legibles de verdad (contraste WCAG) y sin fallar.

import 'dart:math';

import 'package:app/calendario/estilo_evento.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

const _tipos = ['vacaciones', 'permiso_dia', 'permiso_horas', 'ausencia', 'tardanza', 'horas_extra', 'feriado'];

/// Luminancia relativa según WCAG 2.1.
double _luminancia(Color color) {
  double canal(double c) => c <= 0.03928 ? c / 12.92 : pow((c + 0.055) / 1.055, 2.4).toDouble();
  return 0.2126 * canal(color.r) + 0.7152 * canal(color.g) + 0.0722 * canal(color.b);
}

double _contraste(Color a, Color b) {
  final la = _luminancia(a);
  final lb = _luminancia(b);
  return (max(la, lb) + 0.05) / (min(la, lb) + 0.05);
}

void main() {
  test('cada_tipo_tiene_color_distinto', () {
    final distintos = ['vacaciones', 'permiso_dia', 'ausencia', 'tardanza', 'horas_extra', 'feriado'];
    expect({for (final t in distintos) estiloDeTipo(t).fondo}, hasLength(6));
    expect(estiloDeTipo('permiso_dia').fondo, estiloDeTipo('permiso_horas').fondo);
    expect(estiloDeTipo('permiso_dia').texto, estiloDeTipo('permiso_horas').texto);
  });

  test('contraste_de_texto_suficiente', () {
    for (final tipo in [..._tipos, 'desconocido']) {
      final estilo = estiloDeTipo(tipo);
      expect(_contraste(estilo.texto, estilo.fondo), greaterThanOrEqualTo(4.5), reason: tipo);
    }
  });

  test('etiquetas_en_espanol', () {
    expect(estiloDeTipo('vacaciones').etiqueta, 'Vacaciones');
    expect(estiloDeTipo('permiso_dia').etiqueta, 'Permiso');
    expect(estiloDeTipo('permiso_horas').etiqueta, 'Permiso');
    expect(estiloDeTipo('feriado').etiqueta, 'Feriado');
  });

  test('tipo_desconocido_no_falla', () {
    final estilo = estiloDeTipo('algo_nuevo');
    expect(estilo.etiqueta, isNotEmpty);
    expect(estilo.fondo, isNotNull);
  });
}
