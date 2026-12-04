// Pruebas de quién entra a Planilla y su lugar en el menú (desplegable "Planilla").

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:material_ui/material_ui.dart';

import 'package:app/auth/sesion.dart';
import 'package:app/main.dart';
import 'package:app/navegacion/barra_superior.dart';
import 'package:app/navegacion/rutas.dart';

import '../incidencias/apoyo_incidencias.dart';
import 'apoyo_planilla.dart';

Future<ProviderContainer> _abrirComo(WidgetTester tester, String rol, Size tamano) async {
  tester.view.physicalSize = tamano;
  tester.view.devicePixelRatio = 1;
  tester.platformDispatcher.textScaleFactorTestValue = 0.5;
  addTearDown(tester.view.reset);
  addTearDown(tester.platformDispatcher.clearTextScaleFactorTestValue);
  final cliente = MockClient((peticion) async {
    final ruta = peticion.url.path;
    if (ruta == '/api/auth/yo') return http.Response(sesionJson(rol), 200, headers: cabecerasJson);
    if (ruta == '/api/planillas') return respuestaJson([resumenJson()]);
    if (ruta == '/api/planillas/7') return respuestaJson(detalleJson());
    return respuestaJson([]);
  });
  await tester.pumpWidget(
    ProviderScope(overrides: [httpClienteProvider.overrideWithValue(cliente)], child: const AplicacionGestio()),
  );
  await tester.pumpAndSettle();
  return ProviderScope.containerOf(tester.element(find.byType(AplicacionGestio)));
}

void main() {
  test('solo_rrhh_ve_planilla', () {
    expect(rolesPorRuta['/planilla'], {'rrhh'});
    List<String> rutas(String rol) => [for (final e in entradasMenu(rol)) e.ruta];

    expect(rutas('rrhh'), contains('/planilla'));
    for (final rol in ['colaborador', 'supervisor', 'gerencia', 'admin']) {
      expect(rutas(rol), isNot(contains('/planilla')), reason: rol);
    }
  });

  testWidgets('rrhh_entra_por_el_desplegable_planilla', (tester) async {
    await _abrirComo(tester, 'rrhh', const Size(1280, 800));

    expect(find.widgetWithText(TextButton, 'Planilla quincenal'), findsNothing);
    await tester.tap(find.text('Planilla'));
    await tester.pumpAndSettle();
    await tester.tap(find.widgetWithText(PopupMenuItem<String>, 'Planilla quincenal'));
    await tester.pumpAndSettle();

    expect(find.text('Deducciones de ley'), findsOneWidget);
    expect(tester.takeException(), isNull);
  });

  testWidgets('otros_roles_no_entran_a_planilla', (tester) async {
    for (final rol in ['colaborador', 'supervisor', 'gerencia', 'admin']) {
      final contenedor = await _abrirComo(tester, rol, const Size(1280, 800));
      // Colaborador y supervisor ven el desplegable "Planilla", pero solo con "Mis recibos".
      expect(
        find.text('Planilla'),
        rol == 'colaborador' || rol == 'supervisor' ? findsOneWidget : findsNothing,
        reason: rol,
      );
      expect(find.text('Planilla quincenal'), findsNothing, reason: rol);

      contenedor.read(rutasProvider).go('/planilla');
      await tester.pumpAndSettle();
      expect(find.text('Hola, Ana'), findsOneWidget, reason: rol);
      expect(find.text('Deducciones de ley'), findsNothing, reason: rol);
      await tester.pumpWidget(const SizedBox());
    }
  });
}
