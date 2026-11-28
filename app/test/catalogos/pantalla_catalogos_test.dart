// Pruebas de la pantalla de catálogos (RRHH): tipos de permiso, motivos y recargos de horas extra.
// Se simula solo la red con un MockClient; el resto (providers, rutas, widgets) es el real.

import 'dart:convert';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:material_ui/material_ui.dart';

import 'package:app/auth/sesion.dart';
import 'package:app/main.dart';

const _cabeceras = {'content-type': 'application/json; charset=utf-8'};

const _recargos = {
  'diurna_periodo_diurno': '1.25',
  'diurna_periodo_nocturno': '1.50',
  'mixta_iniciada_de_dia_periodo_diurno': '1.25',
  'mixta_iniciada_de_dia_periodo_nocturno': '1.75',
  'mixta_iniciada_de_noche_periodo_diurno': '1.50',
  'mixta_iniciada_de_noche_periodo_nocturno': '1.75',
  'nocturna_periodo_diurno': '1.50',
  'nocturna_periodo_nocturno': '1.75',
  'recargo_descanso_o_domingo': '0.50',
  'recargo_feriado': '1.50',
  'factor_exceso_art36': '2.50',
  'tope_diario_horas': '3',
  'tope_semanal_horas': '9',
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

/// Cliente simulado: sesión rrhh y los tres catálogos con datos fijos.
MockClient _cliente({http.Response Function(http.Request)? alEscribir}) {
  return MockClient((peticion) async {
    final ruta = peticion.url.path;
    if (ruta == '/api/auth/yo') return http.Response(_sesionRrhh(), 200, headers: _cabeceras);
    if (peticion.method != 'GET') {
      return alEscribir?.call(peticion) ?? http.Response('{}', 200, headers: _cabeceras);
    }
    final cuerpo = switch (ruta) {
      '/api/catalogos/tipos-permiso' => [
        {'id': 1, 'nombre': 'Cita médica', 'con_goce_por_defecto': true, 'activo': true},
        {'id': 2, 'nombre': 'Asunto personal', 'con_goce_por_defecto': false, 'activo': true},
      ],
      '/api/catalogos/motivos' => [
        {'id': 1, 'nombre': 'Enfermedad', 'activo': true},
      ],
      _ => _recargos,
    };
    return http.Response(jsonEncode(cuerpo), 200, headers: _cabeceras);
  });
}

Future<void> _abrirCatalogos(WidgetTester tester, MockClient red) async {
  // flutter_test pinta con la fuente Ahem (~2x más ancha que las reales): a 1280 no caben los 5 botones del menú de RRHH.
  tester.view.physicalSize = const Size(1600, 900);
  tester.view.devicePixelRatio = 1;
  addTearDown(tester.view.reset);
  await tester.pumpWidget(
    ProviderScope(overrides: [httpClienteProvider.overrideWithValue(red)], child: const AplicacionGestio()),
  );
  await tester.pumpAndSettle();
  await tester.tap(find.widgetWithText(TextButton, 'Catálogos'));
  await tester.pumpAndSettle();
}

void main() {
  testWidgets('catalogo_muestra_con_goce_por_defecto', (tester) async {
    await _abrirCatalogos(tester, _cliente());

    expect(find.text('Cita médica'), findsOneWidget);
    expect(find.text('Con goce'), findsOneWidget);
    expect(find.text('Sin goce'), findsOneWidget);

    await tester.tap(find.text('Motivos de ausencia y tardanza'));
    await tester.pumpAndSettle();
    expect(find.text('Enfermedad'), findsOneWidget);
  });

  testWidgets('recargo_invalido_muestra_el_mensaje', (tester) async {
    final cuerpos = <String>[];
    final red = _cliente(
      alEscribir: (peticion) {
        cuerpos.add(peticion.body);
        return http.Response(
          jsonEncode({'error': 'recargo_invalido', 'mensaje': 'El tope diario debe ser mayor que cero.'}),
          400,
          headers: _cabeceras,
        );
      },
    );
    await _abrirCatalogos(tester, red);

    await tester.tap(find.text('Recargos de horas extra'));
    await tester.pumpAndSettle();
    expect(find.text('Recargo de feriado'), findsOneWidget);

    await tester.enterText(find.widgetWithText(TextFormField, 'Tope diario (horas)'), '0');
    await tester.ensureVisible(find.widgetWithText(FilledButton, 'Guardar'));
    await tester.tap(find.widgetWithText(FilledButton, 'Guardar'));
    await tester.pumpAndSettle();

    expect(jsonDecode(cuerpos.single)['tope_diario_horas'], '0');
    expect(find.text('El tope diario debe ser mayor que cero.'), findsOneWidget);
  });
}
