// Pruebas de la pantalla Mis solicitudes y de la disponibilidad de días.
// Se simula solo la red con un MockClient; el resto (providers, widgets) es el real.

import 'dart:convert';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:material_ui/material_ui.dart';

import 'package:app/auth/sesion.dart';
import 'package:app/solicitudes/pantalla_mis_solicitudes.dart';
import 'package:app/solicitudes/solicitudes_api.dart';

const _cabeceras = {'content-type': 'application/json; charset=utf-8'};

Map<String, Object?> _solicitud(int id, String estado, {String? motivo, String? mensaje, String tipo = 'vacaciones'}) => {
  'id': id,
  'solicitante': {'id': 1, 'nombre_completo': 'Ana Prueba'},
  'departamento': {'id': 1, 'nombre': 'Ventas'},
  'tipo': tipo,
  'tipo_permiso': null,
  'fecha_inicio': '2027-03-01',
  'fecha_fin': '2027-03-05',
  'hora_inicio': null,
  'hora_fin': null,
  'comentario': null,
  'estado': estado,
  'con_goce': null,
  'motivo_rechazo': motivo,
  'mensaje_devolucion': mensaje,
  'dias_de_cupo': 5,
  'horas': null,
  'enviada_en': '2027-02-01T13:05:00.123',
};

String _sesion() => jsonEncode({
  'id': 1,
  'nombre': 'Ana',
  'apellido': 'Prueba',
  'cedula': '8-1-100',
  'correo': 'ana@empresa.com',
  'rol': 'colaborador',
  'departamento_id': 1,
  'fecha_ingreso': null,
  'salario_mensual': null,
  'debe_cambiar_contrasena': false,
  'bloqueado': false,
  'activo': true,
});

http.Response _json(Object? cuerpo, [int estado = 200]) => http.Response(jsonEncode(cuerpo), estado, headers: _cabeceras);

/// Cliente simulado: sesión colaborador, `mias` con las solicitudes dadas y las escrituras que indique `alEscribir`.
MockClient _cliente(
  List<String> registro,
  List<Map<String, Object?>> solicitudes, {
  http.Response Function(http.Request)? alEscribir,
  List<String>? cuerpos,
}) {
  return MockClient((peticion) async {
    registro.add('${peticion.method} ${peticion.url.path}');
    switch (peticion.url.path) {
      case '/api/auth/yo':
        return http.Response(_sesion(), 200, headers: _cabeceras);
      case '/api/solicitudes/mias':
        return _json(solicitudes);
      case '/api/solicitudes/disponibilidad':
        return _json({'departamento_id': 1, 'limite_por_dia': 1, 'limite_por_hora': 1, 'dias': [], 'franjas_llenas': []});
    }
    cuerpos?.add(peticion.body);
    return alEscribir?.call(peticion) ?? _json(_solicitud(1, 'pendiente_supervisor'), 201);
  });
}

Future<void> _abrirPantalla(WidgetTester tester, MockClient red, {DateTimeRange? rangoDePrueba}) async {
  tester.view.physicalSize = const Size(1280, 800);
  tester.view.devicePixelRatio = 1;
  addTearDown(tester.view.reset);
  await tester.pumpWidget(
    ProviderScope(
      overrides: [httpClienteProvider.overrideWithValue(red)],
      child: MaterialApp(home: PantallaMisSolicitudes(rangoInicialDelFormulario: rangoDePrueba)),
    ),
  );
  await tester.pumpAndSettle();
}

void main() {
  test('seleccionable_bloquea_llenos_y_no_laborables', () {
    final disponibilidad = Disponibilidad.fromJson({
      'departamento_id': 1,
      'limite_por_dia': 1,
      'limite_por_hora': 1,
      'dias': [
        {'fecha': '2027-03-03', 'laborable': true, 'feriado': false, 'lleno': true, 'hora_entrada': '08:00', 'hora_salida': '17:00'},
        {'fecha': '2027-03-06', 'laborable': false, 'feriado': false, 'lleno': false, 'hora_entrada': null, 'hora_salida': null},
      ],
      'franjas_llenas': [],
    });

    expect(disponibilidad.seleccionable(DateTime(2027, 3, 3), 'vacaciones'), isFalse);
    expect(disponibilidad.seleccionable(DateTime(2027, 3, 6), 'vacaciones'), isTrue);
    expect(disponibilidad.seleccionable(DateTime(2027, 3, 3), 'permiso_dia'), isFalse);
    expect(disponibilidad.seleccionable(DateTime(2027, 3, 6), 'permiso_dia'), isFalse);
  });

  testWidgets('mis_solicitudes_muestra_estado_y_mensaje_de_devolucion', (tester) async {
    final red = _cliente([], [
      _solicitud(7, 'devuelta', mensaje: 'El día 03/03/2027 ya no tiene cupo.'),
      _solicitud(8, 'rechazada', motivo: 'Época de cierre.'),
    ]);
    await _abrirPantalla(tester, red);

    expect(find.text('Devuelta'), findsOneWidget);
    expect(find.text('El día 03/03/2027 ya no tiene cupo.'), findsOneWidget);
    expect(find.widgetWithText(OutlinedButton, 'Ajustar y reenviar'), findsOneWidget);
    expect(find.text('Rechazada'), findsOneWidget);
    expect(find.text('Época de cierre.'), findsOneWidget);
    expect(find.text('Nueva solicitud'), findsOneWidget);
  });

  testWidgets('pedir_vacaciones_envia_las_fechas_y_recarga', (tester) async {
    final registro = <String>[];
    final cuerpos = <String>[];
    final red = _cliente(registro, [], cuerpos: cuerpos);
    await _abrirPantalla(tester, red, rangoDePrueba: DateTimeRange(start: DateTime(2027, 3, 1), end: DateTime(2027, 3, 5)));
    registro.clear();

    await tester.tap(find.text('Nueva solicitud'));
    await tester.pumpAndSettle();
    await tester.tap(find.widgetWithText(FilledButton, 'Enviar'));
    await tester.pumpAndSettle();

    expect(registro, ['GET /api/solicitudes/disponibilidad', 'POST /api/solicitudes', 'GET /api/solicitudes/mias']);
    final cuerpo = jsonDecode(cuerpos.single) as Map<String, dynamic>;
    expect(cuerpo['tipo'], 'vacaciones');
    expect(cuerpo['fecha_inicio'], '2027-03-01');
    expect(cuerpo['fecha_fin'], '2027-03-05');
    expect(find.byType(AlertDialog), findsNothing);
  });

  testWidgets('dia_no_disponible_muestra_el_mensaje_de_la_api', (tester) async {
    const mensaje = 'El día 03/03/2027 ya no tiene cupo en tu departamento. Ajusta las fechas.';
    final red = _cliente(
      [],
      [],
      alEscribir: (_) => _json({'error': 'dia_no_disponible', 'mensaje': mensaje}, 409),
    );
    await _abrirPantalla(tester, red, rangoDePrueba: DateTimeRange(start: DateTime(2027, 3, 1), end: DateTime(2027, 3, 5)));

    await tester.tap(find.text('Nueva solicitud'));
    await tester.pumpAndSettle();
    await tester.tap(find.widgetWithText(FilledButton, 'Enviar'));
    await tester.pumpAndSettle();

    expect(find.text(mensaje), findsOneWidget);
    expect(find.byType(AlertDialog), findsOneWidget);
  });

  testWidgets('cancelar_pide_confirmacion_y_envia', (tester) async {
    final registro = <String>[];
    final red = _cliente(registro, [_solicitud(7, 'pendiente_supervisor')]);
    await _abrirPantalla(tester, red);
    registro.clear();

    await tester.tap(find.widgetWithText(OutlinedButton, 'Cancelar'));
    await tester.pumpAndSettle();
    expect(registro, isEmpty);
    await tester.tap(find.widgetWithText(FilledButton, 'Sí, cancelar'));
    await tester.pumpAndSettle();

    expect(registro, ['POST /api/solicitudes/7/cancelar', 'GET /api/solicitudes/mias']);
  });
}
