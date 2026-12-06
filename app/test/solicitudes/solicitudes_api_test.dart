// Pruebas del texto de fechas de una solicitud, en especial el permiso por horas de uno o varios días.

import 'package:flutter_test/flutter_test.dart';

import 'package:app/solicitudes/solicitudes_api.dart';

Solicitud _permisoPorHoras({required String inicio, required String fin}) => Solicitud.fromJson({
  'id': 1,
  'solicitante': {'id': 1, 'nombre_completo': 'Sara Jefa'},
  'departamento': {'id': 1, 'nombre': 'Ventas'},
  'tipo': 'permiso_horas',
  'tipo_permiso': null,
  'fecha_inicio': inicio,
  'fecha_fin': fin,
  'hora_inicio': '14:00',
  'hora_fin': '16:00',
  'comentario': null,
  'estado': 'pendiente',
  'con_goce': null,
  'motivo_rechazo': null,
  'mensaje_devolucion': null,
  'dias_de_cupo': 1,
  'horas': '2',
  'enviada_en': '2026-12-01T13:05:00.123',
});

void main() {
  test('texto_de_fechas_de_permiso_por_horas_de_varios_dias_muestra_el_rango_y_las_horas', () {
    expect(
      _permisoPorHoras(inicio: '2026-12-07', fin: '2026-12-11').textoDeFechas,
      '07/12/2026 al 11/12/2026, 14:00–16:00',
    );
  });

  test('texto_de_fechas_de_permiso_por_horas_de_un_dia_no_cambia', () {
    expect(_permisoPorHoras(inicio: '2026-12-07', fin: '2026-12-07').textoDeFechas, '07/12/2026 14:00–16:00');
  });
}
