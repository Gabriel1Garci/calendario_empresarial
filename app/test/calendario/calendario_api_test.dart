// Pruebas del modelo del calendario y de la llamada a la API; solo se simula la red con un MockClient.

import 'dart:convert';

import 'package:app/api/cliente_api.dart';
import 'package:app/calendario/calendario_api.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';

Map<String, Object?> _evento({
  String tipo = 'vacaciones',
  List<String> fechas = const ['2027-03-02'],
  Object? tipoPermiso,
  bool esMio = false,
}) => {
  'tipo': tipo,
  'persona': {'id': 7, 'nombre_completo': 'Ana Ruiz'},
  'departamento': {'id': 2, 'nombre': 'Ventas'},
  'fechas': fechas,
  'hora_inicio': null,
  'hora_fin': null,
  'tipo_permiso': tipoPermiso,
  'es_mio': esMio,
};

Map<String, Object?> _respuesta({List<Map<String, Object?>> eventos = const []}) => {
  'departamento': {'id': 2, 'nombre': 'Ventas'},
  'feriados': [
    {'fecha': '2027-03-01', 'nombre': 'Feriado de prueba'},
  ],
  'dias': [
    {'fecha': '2027-03-01', 'laborable': false, 'lleno': false},
    {'fecha': '2027-03-02', 'laborable': true, 'lleno': true},
  ],
  'eventos': eventos,
};

CalendarioApi _api(Object cuerpo, {List<Uri>? registro}) => CalendarioApi(
  ClienteApi(
    cliente: MockClient((peticion) async {
      registro?.add(peticion.url);
      return http.Response(jsonEncode(cuerpo), 200, headers: {'content-type': 'application/json; charset=utf-8'});
    }),
  ),
);

void main() {
  test('lee_departamento_feriados_dias_y_eventos', () async {
    final calendario = await _api(
      _respuesta(
        eventos: [
          _evento(
            tipo: 'permiso_horas',
            tipoPermiso: {'id': 3, 'nombre': 'Cita médica'},
            esMio: true,
          )..addAll({'hora_inicio': '09:00', 'hora_fin': '11:00'}),
        ],
      ),
    ).consultar(DateTime(2027, 3, 1), DateTime(2027, 3, 7));

    expect(calendario.departamento, 'Ventas');
    expect(calendario.feriados[DateTime(2027, 3, 1)], 'Feriado de prueba');
    expect(calendario.dias[DateTime(2027, 3, 2)]!.lleno, isTrue);
    expect(calendario.dias[DateTime(2027, 3, 1)]!.laborable, isFalse);
    final evento = calendario.eventosDe(DateTime(2027, 3, 2)).single;
    expect(evento.tipo, 'permiso_horas');
    expect(evento.personaId, 7);
    expect(evento.persona, 'Ana Ruiz');
    expect(evento.departamento, 'Ventas');
    expect(evento.horaInicio, '09:00');
    expect(evento.horaFin, '11:00');
    expect(evento.tipoPermiso, 'Cita médica');
    expect(evento.esMio, isTrue);
  });

  test('tipo_permiso_nulo_queda_nulo_y_toda_la_empresa_no_trae_departamento', () async {
    final cuerpo = _respuesta(eventos: [_evento()])..['departamento'] = null;
    final calendario = await _api(cuerpo).consultar(DateTime(2027, 3, 1), DateTime(2027, 3, 7));
    expect(calendario.departamento, isNull);
    expect(calendario.eventosDe(DateTime(2027, 3, 2)).single.tipoPermiso, isNull);
  });

  test('evento_de_varios_dias_aparece_en_cada_uno', () async {
    final calendario = await _api(
      _respuesta(eventos: [_evento(fechas: ['2026-12-28', '2026-12-29', '2027-01-04'])]),
    ).consultar(DateTime(2026, 12, 27), DateTime(2027, 1, 5));
    for (final dia in [DateTime(2026, 12, 28), DateTime(2026, 12, 29), DateTime(2027, 1, 4)]) {
      expect(calendario.eventosDe(dia), hasLength(1), reason: '$dia');
    }
    expect(calendario.eventosDe(DateTime(2026, 12, 30)), isEmpty);
  });

  test('las_busquedas_ignoran_la_hora_del_dia', () async {
    final calendario = await _api(
      _respuesta(eventos: [_evento()]),
    ).consultar(DateTime(2027, 3, 1), DateTime(2027, 3, 7));
    final conHora = DateTime(2027, 3, 2, 15, 45);
    expect(calendario.eventosDe(conHora), hasLength(1));
    expect(calendario.dias[conHora]!.lleno, isTrue);
    expect(calendario.feriados[DateTime(2027, 3, 1, 23, 59)], 'Feriado de prueba');
  });

  test('envia_el_rango_y_solo_envia_departamento_si_hay', () async {
    final registro = <Uri>[];
    final api = _api(_respuesta(), registro: registro);
    await api.consultar(DateTime(2027, 3, 1, 10), DateTime(2027, 3, 7));
    await api.consultar(DateTime(2027, 3, 1), DateTime(2027, 3, 7), departamentoId: 5);
    expect(registro[0].path, '/api/calendario');
    expect(registro[0].queryParameters, {'desde': '2027-03-01', 'hasta': '2027-03-07'});
    expect(registro[1].queryParameters, {'desde': '2027-03-01', 'hasta': '2027-03-07', 'departamento_id': '5'});
  });
}
