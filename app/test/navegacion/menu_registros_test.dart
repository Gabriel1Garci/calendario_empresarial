// Pruebas del menú desplegable "Registros": quién lo ve, que una sola entrada sigue siendo desplegable
// y que a 1280 px la barra de cada rol no se desborda.

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:material_ui/material_ui.dart';

import 'package:app/auth/sesion.dart';
import 'package:app/main.dart';
import 'package:app/navegacion/barra_superior.dart';

import '../incidencias/apoyo_incidencias.dart';

/// `escalaDeTexto` 0.5 compensa la fuente Ahem de flutter_test (ver barra_superior_test).
Future<void> _abrirComo(WidgetTester tester, String rol, Size tamano) async {
  tester.view.physicalSize = tamano;
  tester.view.devicePixelRatio = 1;
  tester.platformDispatcher.textScaleFactorTestValue = 0.5;
  addTearDown(tester.view.reset);
  addTearDown(tester.platformDispatcher.clearTextScaleFactorTestValue);
  final cliente = MockClient((peticion) async {
    if (peticion.url.path == '/api/auth/yo') return http.Response(sesionJson(rol), 200, headers: cabecerasJson);
    return respuestaJson([]);
  });
  await tester.pumpWidget(
    ProviderScope(overrides: [httpClienteProvider.overrideWithValue(cliente)], child: const AplicacionGestio()),
  );
  await tester.pumpAndSettle();
}

void main() {
  testWidgets('menu_registros_por_rol', (tester) async {
    for (final rol in ['colaborador', 'supervisor', 'rrhh']) {
      await _abrirComo(tester, rol, const Size(1280, 800));

      expect(find.text('Registros').hitTestable(), findsOneWidget, reason: rol);
      // Con una sola entrada sigue siendo desplegable: no hay botón directo.
      expect(find.widgetWithText(TextButton, 'Ausencias y tardanzas'), findsNothing, reason: rol);
      expect(tester.takeException(), isNull, reason: rol);

      await tester.tap(find.text('Registros'));
      await tester.pumpAndSettle();
      await tester.tap(find.text('Ausencias y tardanzas'));
      await tester.pumpAndSettle();
      expect(find.text('Cómo funciona'), findsOneWidget, reason: rol);
      await tester.pumpWidget(const SizedBox());
    }

    for (final rol in ['gerencia', 'admin']) {
      await _abrirComo(tester, rol, const Size(1280, 800));
      expect(find.text('Registros'), findsNothing, reason: rol);
      await tester.pumpWidget(const SizedBox());
    }
  });

  testWidgets('menu_angosto_lista_ausencias_y_tardanzas', (tester) async {
    await _abrirComo(tester, 'colaborador', const Size(700, 800));
    await tester.tap(find.byTooltip('Menú'));
    await tester.pumpAndSettle();

    expect(find.text('Ausencias y tardanzas'), findsOneWidget);
  });

  test('las_entradas_de_registros_son_para_quienes_solicitan', () {
    List<String> rutas(String rol) => [for (final e in entradasMenu(rol)) e.ruta];

    for (final rol in ['colaborador', 'supervisor', 'rrhh']) {
      expect(rutas(rol), contains('/incidencias'), reason: rol);
    }
    for (final rol in ['gerencia', 'admin']) {
      expect(rutas(rol), isNot(contains('/incidencias')), reason: rol);
    }
  });
}
