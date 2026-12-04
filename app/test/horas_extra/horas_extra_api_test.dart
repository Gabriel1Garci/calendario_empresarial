// Pruebas del cliente de la API de horas extra: lectura del JSON, rutas y cuerpos enviados.

import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';

import 'package:app/api/cliente_api.dart';
import 'package:app/horas_extra/horas_extra_api.dart';

import '../incidencias/apoyo_incidencias.dart';
import 'apoyo_horas_extra.dart';

HorasExtraApi _api(List<String> enviados, [Object? respuesta]) => HorasExtraApi(
  ClienteApi(
    cliente: MockClient((peticion) async {
      enviados.add('${peticion.method} ${peticion.url.path} ${peticion.body}');
      return http.Response(jsonEncode(respuesta ?? horasExtraJson()), 200, headers: cabecerasJson);
    }),
  ),
);

void main() {
  test('lee_el_json_con_horas_locales_y_decimales_como_texto', () {
    final registro = HorasExtra.fromJson(horasExtraJson(estado: 'confirmada'));

    expect(registro.persona.nombre, 'Ana Prueba');
    // Las horas son locales de Panamá: sin zona, tal cual.
    expect(registro.inicio.isUtc, isFalse);
    expect(registro.inicio, DateTime(2027, 3, 8, 17));
    expect(registro.fin, DateTime(2027, 3, 8, 20));
    expect(registro.registradaEn.isUtc, isTrue);
    expect(registro.minutos, 180);
    expect(registro.desglose!.totalHoras, '3');
    expect(registro.desglose!.totalMonto, '21.25');
    expect(registro.desglose!.tramos[1].factorTotal, '1.5');
    expect(registro.desglose!.tramos[0].inicio.isUtc, isFalse);
    expect(HorasExtra.fromJson(horasExtraJson(estado: 'rechazada')).desglose, isNull);
  });

  test('textoDeHorario_y_cruce_de_medianoche', () {
    final normal = HorasExtra.fromJson(horasExtraJson());
    expect(normal.textoDeHorario, '08/03/2027 17:00 – 20:00');
    final cruza = HorasExtra.fromJson(horasExtraJson(inicio: '2027-03-08T22:00:00', fin: '2027-03-09T01:00:00'));
    expect(cruza.textoDeHorario, '08/03/2027 22:00 – 09/03/2027 01:00');
    // Terminar a medianoche exacta también cruza.
    final medianoche = HorasExtra.fromJson(horasExtraJson(inicio: '2027-03-08T22:00:00', fin: '2027-03-09T00:00:00'));
    expect(medianoche.textoDeHorario, '08/03/2027 22:00 – 09/03/2027 00:00');
  });

  test('momentoParaApi_arma_fecha_y_hora_sin_zona', () {
    expect(momentoParaApi(DateTime(2027, 3, 8), '17:00'), '2027-03-08T17:00');
    expect(momentoParaApi(DateTime(2026, 12, 31 + 1), '00:30'), '2027-01-01T00:30');
  });

  test('las_llamadas_usan_las_rutas_de_la_api', () async {
    final enviados = <String>[];
    final lista = _api(enviados, [horasExtraJson()]);
    await lista.mias();
    await lista.bandejaSupervisor();
    await lista.bandejaRrhh();
    final una = _api(enviados);
    await una.aprobarSupervisor(4);
    await una.confirmar(5);
    await una.rechazar(6, 'No procede');
    await una.registrar(inicio: '2027-03-08T17:00', fin: '2027-03-08T20:00', comentario: 'Cierre');
    await una.registrar(inicio: '2027-03-08T17:00', fin: '2027-03-08T20:00');

    expect(enviados, [
      'GET /api/horas-extra/mias ',
      'GET /api/horas-extra/bandeja-supervisor ',
      'GET /api/horas-extra/bandeja-rrhh ',
      'POST /api/horas-extra/4/aprobar-supervisor ',
      'POST /api/horas-extra/5/confirmar ',
      'POST /api/horas-extra/6/rechazar {"motivo":"No procede"}',
      'POST /api/horas-extra {"inicio":"2027-03-08T17:00","fin":"2027-03-08T20:00","comentario":"Cierre"}',
      'POST /api/horas-extra {"inicio":"2027-03-08T17:00","fin":"2027-03-08T20:00"}',
    ]);
  });
}
