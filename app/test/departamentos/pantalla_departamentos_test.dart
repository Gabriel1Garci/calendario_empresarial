// Pruebas de la pantalla de departamentos (RRHH) y del resumen de horario.
// Se simula solo la red con un MockClient; el resto (providers, rutas, widgets) es el real.

import 'dart:convert';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:material_ui/material_ui.dart';

import 'package:app/auth/sesion.dart';
import 'package:app/departamentos/departamentos_api.dart';
import 'package:app/main.dart';

import '../apoyo/menu_organizacion.dart';

const _cabeceras = {'content-type': 'application/json; charset=utf-8'};

const _ventas = {
  'id': 1,
  'nombre': 'Ventas',
  'supervisor': null,
  'limite_por_dia': 1,
  'limite_por_hora': 1,
  'horario': {
    'dias_laborables': ['lun', 'mar', 'mie', 'jue', 'vie'],
    'hora_entrada': '08:00',
    'hora_salida': '17:00',
    'almuerzo_minutos': 60,
    'tipo_jornada': 'diurna',
    'horas_efectivas': '8',
    'vigente_desde': '2026-11-27',
  },
  'cantidad_personas': 3,
};

String _sesionRrhh() => jsonEncode({
  'id': 1,
  'nombre': 'Ana',
  'apellido': 'Prueba',
  'cedula': '8-1-100',
  'correo': 'ana@empresa.com',
  'rol': 'rrhh',
  'departamento_id': null,
  'fecha_ingreso': null,
  'salario_mensual': null,
  'debe_cambiar_contrasena': false,
  'bloqueado': false,
  'activo': true,
});

/// Cliente simulado: sesión rrhh, lista con "Ventas" y las escrituras que indique `alEscribir`.
MockClient _cliente(List<String> registro, {http.Response Function(http.Request)? alEscribir}) {
  return MockClient((peticion) async {
    registro.add('${peticion.method} ${peticion.url.path}');
    if (peticion.url.path == '/api/auth/yo') return http.Response(_sesionRrhh(), 200, headers: _cabeceras);
    if (peticion.method == 'GET') return http.Response(jsonEncode([_ventas]), 200, headers: _cabeceras);
    return alEscribir?.call(peticion) ?? http.Response(jsonEncode(_ventas), 200, headers: _cabeceras);
  });
}

Future<void> _abrirDepartamentos(WidgetTester tester, MockClient red) async {
  tester.view.physicalSize = const Size(1280, 800);
  tester.view.devicePixelRatio = 1;
  addTearDown(tester.view.reset);
  await tester.pumpWidget(
    ProviderScope(overrides: [httpClienteProvider.overrideWithValue(red)], child: const AplicacionGestio()),
  );
  await tester.pumpAndSettle();
  await irAOrganizacion(tester, 'Departamentos');
}

http.Response _rechazo(int estado, String codigo, String mensaje) =>
    http.Response(jsonEncode({'error': codigo, 'mensaje': mensaje}), estado, headers: _cabeceras);

void main() {
  testWidgets('rrhh_ve_departamentos_en_el_menu_y_la_tabla', (tester) async {
    await _abrirDepartamentos(tester, _cliente([]));

    expect(find.text('Organización'), findsOneWidget);
    expect(find.text('Ventas'), findsOneWidget);
    expect(find.text('Lun–Vie 08:00–17:00 · diurna'), findsOneWidget);
    expect(find.text('Sin supervisor'), findsOneWidget);
    expect(find.text('Nuevo departamento'), findsOneWidget);
  });

  testWidgets('el botón principal queda debajo del título', (tester) async {
    await _abrirDepartamentos(tester, _cliente([]));
    final titulo = find.byWidgetPredicate((w) => w is Text && w.data == 'Departamentos' && w.style != null);

    expect(tester.getTopLeft(find.text('Nuevo departamento')).dy, greaterThan(tester.getBottomLeft(titulo).dy));
  });

  testWidgets('limite_rechazado_muestra_el_mensaje_de_la_api', (tester) async {
    final red = _cliente(
      [],
      alEscribir: (_) {
        return _rechazo(409, 'limite_menor_que_aprobado', 'Hay más ausencias aprobadas que ese límite.');
      },
    );
    await _abrirDepartamentos(tester, red);

    await tester.ensureVisible(find.widgetWithText(OutlinedButton, 'Límites'));
    await tester.tap(find.widgetWithText(OutlinedButton, 'Límites'));
    await tester.pumpAndSettle();
    await tester.tap(find.widgetWithText(FilledButton, 'Guardar'));
    await tester.pumpAndSettle();

    expect(find.text('Hay más ausencias aprobadas que ese límite.'), findsOneWidget);
    expect(find.byType(AlertDialog), findsOneWidget);
  });

  testWidgets('horario_que_excede_el_maximo_muestra_el_mensaje', (tester) async {
    final red = _cliente(
      [],
      alEscribir: (_) {
        return _rechazo(400, 'horario_excede_maximo_legal', 'La jornada excede el máximo legal.');
      },
    );
    await _abrirDepartamentos(tester, red);

    await tester.ensureVisible(find.widgetWithText(OutlinedButton, 'Horario'));
    await tester.tap(find.widgetWithText(OutlinedButton, 'Horario'));
    await tester.pumpAndSettle();
    await tester.tap(find.widgetWithText(FilledButton, 'Guardar'));
    await tester.pumpAndSettle();

    expect(find.text('La jornada excede el máximo legal.'), findsOneWidget);
    expect(find.byType(AlertDialog), findsOneWidget);
  });

  testWidgets('crear_departamento_envia_el_nombre_y_recarga', (tester) async {
    final registro = <String>[];
    final cuerpos = <String>[];
    final red = _cliente(
      registro,
      alEscribir: (peticion) {
        cuerpos.add(peticion.body);
        return http.Response(jsonEncode(_ventas), 201, headers: _cabeceras);
      },
    );
    await _abrirDepartamentos(tester, red);
    registro.clear();

    await tester.tap(find.text('Nuevo departamento'));
    await tester.pumpAndSettle();
    await tester.enterText(find.widgetWithText(TextFormField, 'Nombre'), 'Compras');
    await tester.tap(find.widgetWithText(FilledButton, 'Guardar'));
    await tester.pumpAndSettle();

    expect(registro, ['POST /api/departamentos', 'GET /api/departamentos']);
    expect(jsonDecode(cuerpos.single), {'nombre': 'Compras'});
    expect(find.byType(AlertDialog), findsNothing);
  });

  group('resumen_de_horario', () {
    HorarioBase horarioCon(List<String> dias) => HorarioBase(
      diasLaborables: dias,
      horaEntrada: '08:00',
      horaSalida: '17:00',
      almuerzoMinutos: 60,
      tipoJornada: 'diurna',
      horasEfectivas: '8',
    );

    test('días sueltos se separan con coma', () {
      expect(horarioCon(['lun', 'mie', 'vie']).resumen, 'Lun, Mié, Vie 08:00–17:00 · diurna');
    });

    test('días consecutivos se escriben como rango', () {
      expect(horarioCon(['lun', 'mar', 'mie', 'jue', 'vie', 'sab']).resumen, 'Lun–Sáb 08:00–17:00 · diurna');
    });

    test('el tipo de jornada mixto se muestra en español', () {
      final horario = HorarioBase(
        diasLaborables: ['lun'],
        horaEntrada: '14:00',
        horaSalida: '22:00',
        almuerzoMinutos: 0,
        tipoJornada: 'mixta_iniciada_de_dia',
        horasEfectivas: '8',
      );
      expect(horario.resumen, 'Lun 14:00–22:00 · mixta iniciada de día');
    });
  });
}
