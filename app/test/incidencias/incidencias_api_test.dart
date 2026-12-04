// Pruebas del cliente de la API de incidencias: lectura del JSON, cuerpos enviados y textos de duración.

import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/testing.dart';

import 'package:app/api/cliente_api.dart';
import 'package:app/incidencias/incidencias_api.dart';

import 'apoyo_incidencias.dart';

void main() {
  test('textoDeMinutos_usa_singular_y_omite_ceros', () {
    expect(textoDeMinutos(90), '1 h 30 min');
    expect(textoDeMinutos(60), '1 h');
    expect(textoDeMinutos(20), '20 min');
    expect(textoDeMinutos(120), '2 h');
    expect(textoDeMinutos(61), '1 h 1 min');
  });

  test('incidencia_lee_el_json_y_arma_sus_textos', () {
    final ausencia = Incidencia.fromJson(incidenciaJson(dias: ['2027-03-08', '2027-03-09']));
    expect(ausencia.textoDeFechas, '08/03/2027 – 09/03/2027');
    expect(ausencia.textoDeDuracion, '2 días');
    expect(ausencia.creadaEn.isUtc, isTrue);

    final unDia = Incidencia.fromJson(incidenciaJson());
    expect(unDia.textoDeFechas, '08/03/2027');
    expect(unDia.textoDeDuracion, '1 día');

    final tardanza = Incidencia.fromJson(incidenciaJson(tipo: 'tardanza', horaLlegada: '09:30', minutos: 90));
    expect(tardanza.textoDeFechas, '08/03/2027 a las 09:30');
    expect(tardanza.textoDeDuracion, '1 h 30 min');
  });

  test('registrar_solo_envia_lo_que_se_indica_y_decidir_envia_la_decision', () async {
    final enviados = <String>[];
    final api = IncidenciasApi(
      ClienteApi(
        cliente: MockClient((peticion) async {
          enviados.add('${peticion.method} ${peticion.url.path} ${peticion.body}');
          return respuestaJson(incidenciaJson(), 201);
        }),
      ),
    );

    await api.registrar(
      tipo: 'ausencia',
      fechaInicio: DateTime(2027, 3, 8),
      fechaFin: DateTime(2027, 3, 9),
      motivoId: 1,
    );
    await api.registrar(
      tipo: 'tardanza',
      fechaInicio: DateTime(2027, 3, 8),
      horaLlegada: '09:30',
      motivoOtro: 'Choque',
      comentario: 'Aviso',
      personaId: 7,
      decision: 'justificada',
    );
    await api.decidir(5, 'injustificada');

    expect(jsonDecode(enviados[0].split(' ').skip(2).join(' ')), {
      'tipo': 'ausencia',
      'fecha_inicio': '2027-03-08',
      'fecha_fin': '2027-03-09',
      'motivo_id': 1,
    });
    expect(jsonDecode(enviados[1].split(' ').skip(2).join(' ')), {
      'tipo': 'tardanza',
      'fecha_inicio': '2027-03-08',
      'hora_llegada': '09:30',
      'motivo_otro': 'Choque',
      'comentario': 'Aviso',
      'persona_id': 7,
      'decision': 'justificada',
    });
    expect(enviados[2], 'POST /api/incidencias/5/decidir {"decision":"injustificada"}');
  });

  test('listas_piden_las_rutas_correctas', () async {
    final rutas = <String>[];
    final api = IncidenciasApi(
      ClienteApi(
        cliente: MockClient((peticion) async {
          rutas.add(peticion.url.path);
          return respuestaJson([incidenciaJson()]);
        }),
      ),
    );

    expect((await api.mias()).single.id, 1);
    await api.delDepartamento();
    await api.pendientes();
    expect(rutas, ['/api/incidencias/mias', '/api/incidencias/departamento', '/api/incidencias/pendientes']);
  });
}
