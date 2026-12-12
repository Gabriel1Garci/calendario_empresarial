// Pruebas de la pantalla Mis solicitudes y de la disponibilidad de días.
// Se simula solo la red con un MockClient; el resto (providers, widgets) es el real.

import 'dart:convert';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:material_ui/material_ui.dart';

import 'package:app/auth/sesion.dart';
import 'package:app/feriados/feriados_api.dart';
import 'package:app/solicitudes/pantalla_mis_solicitudes.dart';
import 'package:app/solicitudes/solicitudes_api.dart';

const _cabeceras = {'content-type': 'application/json; charset=utf-8'};

Map<String, Object?> _solicitud(
  int id,
  String estado, {
  String? motivo,
  String? mensaje,
  String tipo = 'vacaciones',
  String inicio = '2027-03-01',
  String fin = '2027-03-05',
}) => {
  'id': id,
  'solicitante': {'id': 1, 'nombre_completo': 'Ana Prueba'},
  'departamento': {'id': 1, 'nombre': 'Ventas'},
  'tipo': tipo,
  'tipo_permiso': null,
  'fecha_inicio': inicio,
  'fecha_fin': fin,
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

http.Response _json(Object? cuerpo, [int estado = 200]) =>
    http.Response(jsonEncode(cuerpo), estado, headers: _cabeceras);

/// Cliente simulado: sesión colaborador, `mias` con las solicitudes dadas y las escrituras que indique `alEscribir`.
MockClient _cliente(
  List<String> registro,
  List<Map<String, Object?>> solicitudes, {
  http.Response Function(http.Request)? alEscribir,
  List<String>? cuerpos,
}) {
  return MockClient((peticion) async {
    // El nombre de la empresa lo pide la barra; no forma parte de lo que esta prueba observa.
    if (peticion.url.path == '/api/empresa') return _json({'nombre': 'Gestio Libre S.A.'});
    registro.add('${peticion.method} ${peticion.url.path}');
    switch (peticion.url.path) {
      case '/api/auth/yo':
        return http.Response(_sesion(), 200, headers: _cabeceras);
      case '/api/solicitudes/mias':
        return _json(solicitudes);
      case '/api/solicitudes/disponibilidad':
        return _json({
          'departamento_id': 1,
          'limite_por_dia': 1,
          'limite_por_hora': 1,
          'dias': [],
          'franjas_llenas': [],
        });
      case '/api/saldo/mio':
        return _json({
          'fecha_ingreso': '2026-01-05',
          'saldo': {
            'acumulados': '30',
            'tomados': '0',
            'en_tramite': '0',
            'ajustes': '0',
            'disponibles': '30',
            'disponibles_enteros': 30,
          },
          'ajustes': [],
        });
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
        {
          'fecha': '2027-03-03',
          'laborable': true,
          'feriado': false,
          'lleno': true,
          'hora_entrada': '08:00',
          'hora_salida': '17:00',
        },
        {
          'fecha': '2027-03-06',
          'laborable': false,
          'feriado': false,
          'lleno': false,
          'hora_entrada': null,
          'hora_salida': null,
        },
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

  testWidgets('el botón principal queda debajo del título', (tester) async {
    await _abrirPantalla(tester, _cliente([], [_solicitud(7, 'pendiente_supervisor')]));
    final titulo = find.byWidgetPredicate((w) => w is Text && w.data == 'Mis solicitudes' && w.style != null);

    expect(tester.getTopLeft(find.text('Nueva solicitud')).dy, greaterThan(tester.getBottomLeft(titulo).dy));
  });

  testWidgets('sin solicitudes muestra el texto vacío', (tester) async {
    await _abrirPantalla(tester, _cliente([], []));

    expect(find.text('Todavía no tienes solicitudes.'), findsOneWidget);
  });

  testWidgets('pedir_vacaciones_envia_las_fechas_y_recarga', (tester) async {
    final registro = <String>[];
    final cuerpos = <String>[];
    final red = _cliente(registro, [], cuerpos: cuerpos);
    await _abrirPantalla(
      tester,
      red,
      rangoDePrueba: DateTimeRange(start: DateTime(2027, 3, 1), end: DateTime(2027, 3, 5)),
    );
    registro.clear();

    await tester.tap(find.text('Nueva solicitud'));
    await tester.pumpAndSettle();
    await tester.tap(find.widgetWithText(FilledButton, 'Enviar'));
    await tester.pumpAndSettle();

    expect(registro, [
      'GET /api/solicitudes/disponibilidad',
      'GET /api/saldo/mio',
      'POST /api/solicitudes',
      'GET /api/solicitudes/mias',
    ]);
    final cuerpo = jsonDecode(cuerpos.single) as Map<String, dynamic>;
    expect(cuerpo['tipo'], 'vacaciones');
    expect(cuerpo['fecha_inicio'], '2027-03-01');
    expect(cuerpo['fecha_fin'], '2027-03-05');
    expect(find.byType(AlertDialog), findsNothing);
  });

  testWidgets('dia_no_disponible_muestra_el_mensaje_de_la_api', (tester) async {
    const mensaje = 'El día 03/03/2027 ya no tiene cupo en tu departamento. Ajusta las fechas.';
    final red = _cliente([], [], alEscribir: (_) => _json({'error': 'dia_no_disponible', 'mensaje': mensaje}, 409));
    await _abrirPantalla(
      tester,
      red,
      rangoDePrueba: DateTimeRange(start: DateTime(2027, 3, 1), end: DateTime(2027, 3, 5)),
    );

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

  testWidgets('cancelar_se_ofrece_en_pendientes_devueltas_y_aprobadas_futuras', (tester) async {
    final permitidas = [
      _solicitud(1, 'pendiente_supervisor'),
      _solicitud(2, 'pendiente_rrhh'),
      _solicitud(3, 'devuelta', mensaje: 'x'),
      _solicitud(4, 'aprobada'),
    ];
    await _abrirPantalla(tester, _cliente([], permitidas));
    expect(find.widgetWithText(OutlinedButton, 'Cancelar'), findsNWidgets(4));
  });

  testWidgets('cancelar_no_se_ofrece_en_aprobadas_que_ya_empezaron_ni_en_rechazadas_o_canceladas', (tester) async {
    final ahora = DateTime.now();
    final hoy = fechaParaApi(DateTime(ahora.year, ahora.month, ahora.day));
    final noPermitidas = [
      _solicitud(5, 'aprobada', inicio: '2020-01-01', fin: '2020-01-02'),
      _solicitud(6, 'aprobada', inicio: hoy, fin: hoy),
      _solicitud(7, 'rechazada', motivo: 'x'),
      _solicitud(8, 'cancelada'),
    ];
    await _abrirPantalla(tester, _cliente([], noPermitidas));
    expect(find.widgetWithText(OutlinedButton, 'Cancelar'), findsNothing);
  });

  testWidgets('ajustar_y_reenviar_precarga_el_formulario_y_envia_put', (tester) async {
    final registro = <String>[];
    final cuerpos = <String>[];
    final red = _cliente(registro, [_solicitud(7, 'devuelta', mensaje: 'Sin cupo.')], cuerpos: cuerpos);
    await _abrirPantalla(tester, red);
    registro.clear();

    await tester.tap(find.widgetWithText(OutlinedButton, 'Ajustar y reenviar'));
    await tester.pumpAndSettle();
    expect(find.text('01/03/2027'), findsOneWidget);
    expect(find.text('05/03/2027'), findsOneWidget);
    expect(find.text('Vacaciones'), findsWidgets);
    await tester.tap(find.widgetWithText(FilledButton, 'Enviar'));
    await tester.pumpAndSettle();

    expect(registro, [
      'GET /api/solicitudes/disponibilidad',
      'GET /api/saldo/mio',
      'PUT /api/solicitudes/7',
      'GET /api/solicitudes/mias',
    ]);
    final cuerpo = jsonDecode(cuerpos.single) as Map<String, dynamic>;
    expect(cuerpo['fecha_inicio'], '2027-03-01');
    expect(cuerpo['fecha_fin'], '2027-03-05');
  });

  testWidgets('reenviar_una_devuelta_con_fechas_pasadas_abre_el_calendario_sin_fallar', (tester) async {
    final red = _cliente([], [_solicitud(7, 'devuelta', mensaje: 'x', inicio: '2020-01-01', fin: '2020-01-02')]);
    await _abrirPantalla(tester, red);

    await tester.tap(find.widgetWithText(OutlinedButton, 'Ajustar y reenviar'));
    await tester.pumpAndSettle();
    await tester.tap(find.widgetWithText(TextFormField, '01/01/2020'));
    await tester.pumpAndSettle();

    expect(tester.takeException(), isNull);
    expect(find.byType(DatePickerDialog), findsOneWidget);
  });
}
