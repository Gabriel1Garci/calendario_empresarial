// Pruebas de quién entra a Horas extra y de su lugar en el menú (desplegable "Registros", sin desbordes a 1280 px).

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:material_ui/material_ui.dart';

import 'package:app/auth/sesion.dart';
import 'package:app/main.dart';
import 'package:app/navegacion/barra_superior.dart';
import 'package:app/navegacion/rutas.dart';
import 'package:app/usuarios/roles.dart';

import '../incidencias/apoyo_incidencias.dart';

/// `escalaDeTexto` 0.5 compensa la fuente Ahem de flutter_test (ver barra_superior_test).
Future<ProviderContainer> _abrirComo(WidgetTester tester, String rol, Size tamano) async {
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
  return ProviderScope.containerOf(tester.element(find.byType(AplicacionGestio)));
}

void main() {
  test('solo_colaborador_y_supervisor_registran_horas_extra', () {
    expect(rolesQueRegistranHorasExtra, {'colaborador', 'supervisor'});
    expect(rolesPorRuta['/horas-extra'], rolesQueRegistranHorasExtra);
  });

  testWidgets('colaborador_y_supervisor_entran_por_el_menu', (tester) async {
    for (final rol in ['colaborador', 'supervisor']) {
      await _abrirComo(tester, rol, const Size(1280, 800));
      expect(tester.takeException(), isNull, reason: rol);

      await tester.tap(find.text('Registros'));
      await tester.pumpAndSettle();
      await tester.tap(find.widgetWithText(PopupMenuItem<String>, 'Horas extra'));
      await tester.pumpAndSettle();
      expect(find.text('Nuevo registro'), findsOneWidget, reason: rol);
      expect(find.text('Termina al día siguiente'), findsOneWidget, reason: rol);
      await tester.pumpWidget(const SizedBox());
    }
  });

  testWidgets('rrhh_no_entra_a_registrar', (tester) async {
    final contenedor = await _abrirComo(tester, 'rrhh', const Size(1280, 800));
    expect(tester.takeException(), isNull);

    // Para RRHH el desplegable sigue con una sola entrada.
    await tester.tap(find.text('Registros'));
    await tester.pumpAndSettle();
    expect(find.text('Ausencias y tardanzas'), findsOneWidget);
    expect(find.widgetWithText(PopupMenuItem<String>, 'Horas extra'), findsNothing);
    await tester.tapAt(const Offset(5, 5));
    await tester.pumpAndSettle();

    contenedor.read(rutasProvider).go('/horas-extra');
    await tester.pumpAndSettle();
    expect(find.text('Hola, Ana'), findsOneWidget);
    expect(find.text('Termina al día siguiente'), findsNothing);
  });

  testWidgets('gerencia_y_admin_no_entran', (tester) async {
    for (final rol in ['gerencia', 'admin']) {
      final contenedor = await _abrirComo(tester, rol, const Size(1280, 800));
      contenedor.read(rutasProvider).go('/horas-extra');
      await tester.pumpAndSettle();

      expect(find.text('Hola, Ana'), findsOneWidget, reason: rol);
      expect(find.text('Termina al día siguiente'), findsNothing, reason: rol);
      await tester.pumpWidget(const SizedBox());
    }
  });

  testWidgets('menu_angosto_lista_horas_extra_para_quien_las_registra', (tester) async {
    await _abrirComo(tester, 'supervisor', const Size(700, 800));
    await tester.tap(find.byTooltip('Menú'));
    await tester.pumpAndSettle();

    expect(find.widgetWithText(PopupMenuItem<String>, 'Horas extra'), findsOneWidget);
    expect(find.text('Ausencias y tardanzas'), findsOneWidget);
  });

  test('las_entradas_de_horas_extra_son_para_quienes_las_registran', () {
    List<String> rutas(String rol) => [for (final e in entradasMenu(rol)) e.ruta];

    for (final rol in ['colaborador', 'supervisor']) {
      expect(rutas(rol), contains('/horas-extra'), reason: rol);
    }
    for (final rol in ['rrhh', 'gerencia', 'admin']) {
      expect(rutas(rol), isNot(contains('/horas-extra')), reason: rol);
    }
  });
}
