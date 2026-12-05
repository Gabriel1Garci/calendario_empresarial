// Pruebas de quién ve el menú Reportes y quién entra a /gerencia.

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import 'package:app/navegacion/barra_superior.dart';
import 'package:app/navegacion/rutas.dart';
import 'package:app/usuarios/roles.dart';

import 'apoyo_gerencia.dart';

void main() {
  test('roles del panel y de la auditoría', () {
    expect(rolesConPanelGerencia, {'gerencia', 'rrhh'});
    expect(rolesConAuditoria, {'rrhh', 'admin'});
    expect(rolesPorRuta['/gerencia'], rolesConPanelGerencia);
  });

  test('el menú plano trae Panel de Gerencia solo para Gerencia y RRHH', () {
    List<String> rutas(String rol) => [for (final e in entradasMenu(rol)) e.ruta];
    expect(rutas('gerencia'), ['/', '/calendario', '/gerencia']);
    expect(rutas('rrhh'), contains('/gerencia'));
    for (final rol in ['colaborador', 'supervisor', 'admin']) {
      expect(rutas(rol), isNot(contains('/gerencia')), reason: rol);
    }
  });

  testWidgets(
    'Gerencia ve Reportes con solo Panel de Gerencia; RRHH ve Panel; colaborador y supervisor no ven Reportes',
    (tester) async {
      await abrirComo(tester, 'gerencia', tamano: const Size(1280, 800));
      expect(find.text('Reportes'), findsOneWidget);
      await tester.tap(find.text('Reportes'));
      await tester.pumpAndSettle();
      expect(find.widgetWithText(PopupMenuItem<String>, 'Panel de Gerencia'), findsOneWidget);
      expect(find.byType(PopupMenuItem<String>), findsOneWidget);
      await tester.tap(find.widgetWithText(PopupMenuItem<String>, 'Panel de Gerencia'));
      await tester.pumpAndSettle();
      expect(find.text('Ranking por persona'), findsOneWidget);
      await tester.pumpWidget(const SizedBox());

      await abrirComo(tester, 'rrhh', tamano: const Size(1280, 800));
      await tester.tap(find.text('Reportes'));
      await tester.pumpAndSettle();
      expect(find.widgetWithText(PopupMenuItem<String>, 'Panel de Gerencia'), findsOneWidget);
      await tester.pumpWidget(const SizedBox());

      for (final rol in ['colaborador', 'supervisor']) {
        await abrirComo(tester, rol, tamano: const Size(1280, 800));
        expect(find.text('Reportes'), findsNothing, reason: rol);
        await tester.pumpWidget(const SizedBox());
      }
    },
  );

  testWidgets('/gerencia redirige si el rol no tiene acceso', (tester) async {
    for (final rol in ['colaborador', 'supervisor', 'admin']) {
      final contenedor = await abrirComo(tester, rol, tamano: const Size(1280, 800));
      contenedor.read(rutasProvider).go('/gerencia');
      await tester.pumpAndSettle();
      expect(find.text('Hola, Ana'), findsOneWidget, reason: rol);
      expect(find.text('Ranking por persona'), findsNothing, reason: rol);
      await tester.pumpWidget(const SizedBox());
    }
  });
}
