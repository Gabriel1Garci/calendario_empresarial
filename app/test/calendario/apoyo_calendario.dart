// Ayudante de pruebas del calendario: respuestas JSON de la API simulada y la forma de abrir la pantalla.
// Solo se simula la red con un MockClient; providers y widgets son los reales.

import 'dart:convert';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:material_ui/material_ui.dart';

import 'package:app/auth/sesion.dart';
import 'package:app/calendario/pantalla_calendario.dart';
import 'package:app/tema/tema.dart';

const cabecerasJson = {'content-type': 'application/json; charset=utf-8'};

/// Un evento del JSON de la API.
Map<String, Object?> eventoJson({
  String tipo = 'vacaciones',
  int personaId = 7,
  String persona = 'Ana Ruiz',
  String departamento = 'Ventas',
  List<String> fechas = const ['2027-03-02'],
  String? horaInicio,
  String? horaFin,
  Object? tipoPermiso,
  bool esMio = false,
}) => {
  'tipo': tipo,
  'persona': {'id': personaId, 'nombre_completo': persona},
  'departamento': {'id': 2, 'nombre': departamento},
  'fechas': fechas,
  'hora_inicio': horaInicio,
  'hora_fin': horaFin,
  'tipo_permiso': tipoPermiso,
  'es_mio': esMio,
};

/// La respuesta completa de `GET /api/calendario`.
Map<String, Object?> respuestaJson({
  List<Map<String, Object?>> eventos = const [],
  List<Map<String, Object?>> feriados = const [],
  List<Map<String, Object?>> dias = const [],
  Object? departamento = const {'id': 2, 'nombre': 'Ventas'},
}) => {'departamento': departamento, 'feriados': feriados, 'dias': dias, 'eventos': eventos};

Map<String, Object?> departamentoJson(int id, String nombre) => {
  'id': id,
  'nombre': nombre,
  'supervisor': null,
  'limite_por_dia': 2,
  'limite_por_hora': 1,
  'horario': {
    'dias_laborables': ['lun', 'mar', 'mie', 'jue', 'vie'],
    'hora_entrada': '08:00',
    'hora_salida': '17:00',
    'almuerzo_minutos': 60,
    'tipo_jornada': 'diurna',
    'horas_efectivas': '8',
  },
  'cantidad_personas': 3,
};

http.Response respuestaHttp(Object? cuerpo, [int estado = 200]) =>
    http.Response(jsonEncode(cuerpo), estado, headers: cabecerasJson);

String sesionJson(String rol) => jsonEncode({
  'id': 9,
  'nombre': 'Sara',
  'apellido': 'Jefa',
  'cedula': '8-1-200',
  'correo': 'sara@empresa.com',
  'rol': rol,
  'departamento_id': 2,
  'fecha_ingreso': null,
  'salario_mensual': null,
  'debe_cambiar_contrasena': false,
  'bloqueado': false,
  'activo': true,
});

/// Red simulada: sesión con el rol dado, departamentos y el calendario que decida `alCalendario`.
MockClient clienteCalendario(
  String rol, {
  Future<http.Response> Function(Uri)? alCalendario,
  List<Uri>? registro,
  List<Map<String, Object?>> departamentos = const [],
}) => MockClient((peticion) async {
  switch (peticion.url.path) {
    case '/api/auth/yo':
      return http.Response(sesionJson(rol), 200, headers: cabecerasJson);
    case '/api/departamentos':
      return respuestaHttp(departamentos);
    case '/api/calendario':
      registro?.add(peticion.url);
      return alCalendario != null ? alCalendario(peticion.url) : respuestaHttp(respuestaJson());
  }
  return http.Response('{"error":"no_encontrado","mensaje":"No existe."}', 404, headers: cabecerasJson);
});

/// Monta la pantalla con un "hoy" fijo y NO espera a que terminen las peticiones del calendario.
/// La sesión sí se resuelve antes, como en la app real (el guardia de rutas no deja entrar sin ella).
Future<void> abrirSinEsperar(WidgetTester tester, MockClient red, {DateTime? hoy}) async {
  final contenedor = ProviderContainer(overrides: [httpClienteProvider.overrideWithValue(red)]);
  addTearDown(contenedor.dispose);
  await contenedor.read(sesionProvider.future);
  await tester.pumpWidget(
    UncontrolledProviderScope(
      container: contenedor,
      child: MaterialApp(
        theme: temaGestio(),
        home: PantallaCalendario(hoy: hoy ?? DateTime(2027, 3, 10)),
      ),
    ),
  );
  await tester.pump();
}

/// Abre la pantalla con un tamaño de ventana y un "hoy" fijo, y espera a que todo cargue.
Future<void> abrirCalendario(
  WidgetTester tester,
  MockClient red, {
  Size tamano = const Size(1000, 900),
  DateTime? hoy,
}) async {
  tester.view.physicalSize = tamano;
  tester.view.devicePixelRatio = 1;
  addTearDown(tester.view.reset);
  await abrirSinEsperar(tester, red, hoy: hoy);
  await tester.pumpAndSettle();
}
