// Pruebas de quién ve Auditoría en el menú Reportes y quién entra a /auditoria.

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import 'package:app/navegacion/barra_superior.dart';
import 'package:app/navegacion/rutas.dart';
import 'package:app/usuarios/roles.dart';

import 'apoyo_auditoria.dart';

void main() {
  test('rolesConAuditoria y el menú plano', () {
    expect(rolesPorRuta['/auditoria'], rolesConAuditoria);
    List<String> rutas(String rol) => [for (final e in entradasMenu(rol)) e.ruta];
    expect(rutas('admin'), ['/', '/usuarios', '/auditoria']);
    expect(rutas('rrhh'), containsAll(['/gerencia', '/auditoria']));
    for (final rol in ['colaborador', 'supervisor', 'gerencia']) {
      expect(rutas(rol), isNot(contains('/auditoria')), reason: rol);
    }
  });

  testWidgets('Admin ve Reportes con solo Auditoría; RRHH ve ambas', (tester) async {
    await abrirAuditoriaComo(tester, 'admin', tamano: const Size(1280, 800), irAAuditoria: false);
    await tester.tap(find.text('Reportes'));
    await tester.pumpAndSettle();
    expect(find.byType(PopupMenuItem<String>), findsOneWidget);
    await tester.tap(find.widgetWithText(PopupMenuItem<String>, 'Auditoría'));
    await tester.pumpAndSettle();
    expect(find.text('Limpiar filtros'), findsOneWidget);
    await tester.pumpWidget(const SizedBox());

    await abrirAuditoriaComo(tester, 'rrhh', tamano: const Size(1280, 800), irAAuditoria: false);
    await tester.tap(find.text('Reportes'));
    await tester.pumpAndSettle();
    expect(find.widgetWithText(PopupMenuItem<String>, 'Panel de Gerencia'), findsOneWidget);
    expect(find.widgetWithText(PopupMenuItem<String>, 'Auditoría'), findsOneWidget);
  });

  testWidgets('/auditoria redirige si el rol no tiene acceso', (tester) async {
    for (final rol in ['colaborador', 'supervisor', 'gerencia']) {
      final contenedor = await abrirAuditoriaComo(tester, rol, tamano: const Size(1280, 800), irAAuditoria: false);
      contenedor.read(rutasProvider).go('/auditoria');
      await tester.pumpAndSettle();
      expect(find.text('Limpiar filtros'), findsNothing, reason: rol);
      await tester.pumpWidget(const SizedBox());
    }
  });
}
