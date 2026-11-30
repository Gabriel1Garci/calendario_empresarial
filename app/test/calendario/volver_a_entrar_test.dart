// Investigación V5: al salir del Calendario (o de Mi portal) y volver a entrar por el menú, ¿se vuelve a pedir a la API?
// Si no, un provider que sobrevive a la navegación dejaría datos viejos. Solo se simula la red.

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import 'package:app/auth/sesion.dart';
import 'package:app/main.dart';

import 'apoyo_calendario.dart';

void main() {
  Future<void> abrirAplicacion(WidgetTester tester, List<Uri> registro) async {
    tester.view.physicalSize = const Size(1280, 900);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    await tester.pumpWidget(
      ProviderScope(
        overrides: [httpClienteProvider.overrideWithValue(clienteCalendario('colaborador', registro: registro))],
        child: const AplicacionGestio(),
      ),
    );
    await tester.pumpAndSettle();
  }

  Future<void> irAlMenu(WidgetTester tester, String texto) async {
    await tester.tap(find.widgetWithText(TextButton, texto));
    await tester.pumpAndSettle();
  }

  testWidgets('al_volver_al_calendario_por_el_menu_se_vuelve_a_pedir', (tester) async {
    final registro = <Uri>[];
    await abrirAplicacion(tester, registro);
    await irAlMenu(tester, 'Calendario');
    final primera = registro.length;
    expect(primera, greaterThan(0));
    final rango = registro.last.query;

    await irAlMenu(tester, 'Inicio');
    final alSalir = registro.length;
    await irAlMenu(tester, 'Calendario');

    expect(registro.length, greaterThan(alSalir), reason: 'volver al Calendario debe pedir de nuevo');
    expect(registro.last.query, rango);
  });

  testWidgets('al_volver_a_mi_portal_por_el_menu_se_vuelve_a_pedir', (tester) async {
    final registro = <Uri>[];
    await abrirAplicacion(tester, registro);
    final alEntrar = registro.length;
    expect(alEntrar, greaterThan(0), reason: 'Mi portal pide la disponibilidad del equipo');

    await irAlMenu(tester, 'Calendario');
    final alSalir = registro.length;
    await irAlMenu(tester, 'Inicio');

    expect(registro.length, greaterThan(alSalir), reason: 'volver a Mi portal debe pedir de nuevo');
  });
}
