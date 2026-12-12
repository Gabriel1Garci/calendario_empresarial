// Pruebas de la pantalla de feriados (RRHH). Se simula solo la red con un MockClient;
// el resto (providers, rutas, widgets) es el real.

import 'dart:convert';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:material_ui/material_ui.dart';

import 'package:app/auth/sesion.dart';
import 'package:app/main.dart';

import '../apoyo/menu_organizacion.dart';

const _cabeceras = {'content-type': 'application/json; charset=utf-8'};

const _anioNuevo = {
  'id': 1,
  'fecha': '2026-01-01',
  'nombre': 'Año Nuevo',
  'activo': true,
  'precargado': true,
  'recurrente': false,
};
const _navidad = {
  'id': 2,
  'fecha': '2026-12-25',
  'nombre': 'Navidad',
  'activo': true,
  'precargado': false,
  'recurrente': true,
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

/// Cliente simulado: sesión rrhh, lista con `lista` y las escrituras que indique `alEscribir`.
MockClient _cliente(
  List<String> registro, {
  http.Response Function(http.Request)? alEscribir,
  List<Map<String, Object>> lista = const [_anioNuevo],
}) {
  return MockClient((peticion) async {
    registro.add('${peticion.method} ${peticion.url.path}');
    if (peticion.url.path == '/api/auth/yo') return http.Response(_sesionRrhh(), 200, headers: _cabeceras);
    if (peticion.method == 'GET') return http.Response(jsonEncode(lista), 200, headers: _cabeceras);
    return alEscribir?.call(peticion) ?? http.Response(jsonEncode(_anioNuevo), 200, headers: _cabeceras);
  });
}

Future<void> _abrirFeriados(WidgetTester tester, MockClient red) async {
  tester.view.physicalSize = const Size(1280, 800);
  tester.view.devicePixelRatio = 1;
  addTearDown(tester.view.reset);
  await tester.pumpWidget(
    ProviderScope(overrides: [httpClienteProvider.overrideWithValue(red)], child: const AplicacionGestio()),
  );
  await tester.pumpAndSettle();
  await irAOrganizacion(tester, 'Feriados');
}

http.Response _rechazo(int estado, String codigo, String mensaje) =>
    http.Response(jsonEncode({'error': codigo, 'mensaje': mensaje}), estado, headers: _cabeceras);

/// Abre "Agregar feriado", escribe el nombre y elige el 16 de febrero del año mostrado como *Desde*.
/// Con `hasta` elige además ese día de febrero como *Hasta*; con `recurrente` marca "Se repite cada año".
Future<void> _agregarFeriadoDel16DeFebrero(WidgetTester tester, {int? hasta, bool recurrente = false}) async {
  await tester.tap(find.text('Agregar feriado'));
  await tester.pumpAndSettle();
  await tester.enterText(find.widgetWithText(TextFormField, 'Nombre'), 'Carnaval');
  await tester.tap(find.widgetWithText(TextFormField, 'Desde'));
  await tester.pumpAndSettle();
  // El selector abre en enero; un mes adelante está febrero.
  await tester.tap(find.byTooltip('Next month'));
  await tester.pumpAndSettle();
  await tester.tap(find.text('16'));
  await tester.tap(find.text('OK'));
  await tester.pumpAndSettle();
  if (hasta != null) {
    await tester.tap(find.widgetWithText(TextFormField, 'Hasta (opcional)'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('$hasta'));
    await tester.tap(find.text('OK'));
    await tester.pumpAndSettle();
  }
  if (recurrente) {
    await tester.tap(find.text('Se repite cada año'));
    await tester.pumpAndSettle();
  }
  await tester.tap(find.widgetWithText(FilledButton, 'Guardar'));
  await tester.pumpAndSettle();
}

void main() {
  final anio = DateTime.now().year;

  testWidgets('el botón principal queda debajo del título', (tester) async {
    await _abrirFeriados(tester, _cliente([]));
    final titulo = find.byWidgetPredicate((w) => w is Text && w.data == 'Feriados' && w.style != null);

    expect(tester.getTopLeft(find.text('Agregar feriado')).dy, greaterThan(tester.getBottomLeft(titulo).dy));
  });

  testWidgets('feriados_muestra_precargados_y_agrega_uno', (tester) async {
    final registro = <String>[];
    final cuerpos = <String>[];
    final red = _cliente(
      registro,
      alEscribir: (peticion) {
        cuerpos.add(peticion.body);
        return http.Response(jsonEncode([_anioNuevo]), 201, headers: _cabeceras);
      },
    );
    await _abrirFeriados(tester, red);

    expect(find.text('01/01/2026'), findsOneWidget);
    expect(find.text('Año Nuevo'), findsOneWidget);
    expect(find.text('Precargado'), findsOneWidget);
    expect(find.text('Activo'), findsOneWidget);
    expect(registro.last, 'GET /api/feriados');

    registro.clear();
    await _agregarFeriadoDel16DeFebrero(tester);

    expect(jsonDecode(cuerpos.single), {'fecha': '$anio-02-16', 'nombre': 'Carnaval', 'recurrente': false});
    expect(registro, ['POST /api/feriados', 'GET /api/feriados']);
    expect(find.byType(AlertDialog), findsNothing);
  });

  testWidgets('fecha_repetida_muestra_el_mensaje', (tester) async {
    final red = _cliente([], alEscribir: (_) => _rechazo(409, 'feriado_duplicado', 'Ya hay un feriado el 16/02/2026.'));
    await _abrirFeriados(tester, red);

    await _agregarFeriadoDel16DeFebrero(tester);

    expect(find.text('Ya hay un feriado el 16/02/2026.'), findsOneWidget);
    expect(find.byType(AlertDialog), findsOneWidget);
  });

  testWidgets('desactivar_feriado_envia_activo_false', (tester) async {
    final registro = <String>[];
    final cuerpos = <String>[];
    final red = _cliente(
      registro,
      alEscribir: (peticion) {
        cuerpos.add(peticion.body);
        return http.Response(jsonEncode(_anioNuevo), 200, headers: _cabeceras);
      },
    );
    await _abrirFeriados(tester, red);
    registro.clear();

    await tester.tap(find.widgetWithText(OutlinedButton, 'Desactivar'));
    await tester.pumpAndSettle();

    expect(jsonDecode(cuerpos.single), {
      'fecha': '2026-01-01',
      'nombre': 'Año Nuevo',
      'activo': false,
      'recurrente': false,
    });
    expect(registro, ['PUT /api/feriados/1', 'GET /api/feriados']);
  });

  testWidgets('crear_rango_envia_fecha_fin_y_recurrente', (tester) async {
    final cuerpos = <String>[];
    final red = _cliente(
      [],
      alEscribir: (peticion) {
        cuerpos.add(peticion.body);
        return http.Response(jsonEncode([_anioNuevo]), 201, headers: _cabeceras);
      },
    );
    await _abrirFeriados(tester, red);

    await _agregarFeriadoDel16DeFebrero(tester, hasta: 18, recurrente: true);

    expect(jsonDecode(cuerpos.single), {
      'fecha': '$anio-02-16',
      'fecha_fin': '$anio-02-18',
      'nombre': 'Carnaval',
      'recurrente': true,
    });
    expect(find.byType(AlertDialog), findsNothing);
  });

  testWidgets('hasta_vacio_crea_un_dia', (tester) async {
    final cuerpos = <String>[];
    final red = _cliente(
      [],
      alEscribir: (peticion) {
        cuerpos.add(peticion.body);
        return http.Response(jsonEncode([_anioNuevo]), 201, headers: _cabeceras);
      },
    );
    await _abrirFeriados(tester, red);

    await _agregarFeriadoDel16DeFebrero(tester);

    expect(jsonDecode(cuerpos.single), isNot(contains('fecha_fin')));
  });

  testWidgets('recurrente_muestra_cada_anio_en_la_lista', (tester) async {
    await _abrirFeriados(tester, _cliente([], lista: [_anioNuevo, _navidad]));

    expect(find.text('Cada año'), findsOneWidget);
    expect(find.text('Navidad'), findsOneWidget);
  });

  testWidgets('editar_muestra_y_envia_se_repite_cada_anio', (tester) async {
    final cuerpos = <String>[];
    final red = _cliente(
      [],
      lista: [_navidad],
      alEscribir: (peticion) {
        cuerpos.add(peticion.body);
        return http.Response(jsonEncode(_navidad), 200, headers: _cabeceras);
      },
    );
    await _abrirFeriados(tester, red);

    await tester.tap(find.widgetWithText(OutlinedButton, 'Editar'));
    await tester.pumpAndSettle();
    expect(find.widgetWithText(TextFormField, 'Hasta (opcional)'), findsNothing);
    expect(tester.widget<CheckboxListTile>(find.byType(CheckboxListTile)).value, isTrue);

    await tester.tap(find.text('Se repite cada año'));
    await tester.pumpAndSettle();
    await tester.tap(find.widgetWithText(FilledButton, 'Guardar'));
    await tester.pumpAndSettle();

    expect(jsonDecode(cuerpos.single), {
      'fecha': '2026-12-25',
      'nombre': 'Navidad',
      'activo': true,
      'recurrente': false,
    });
  });
}
