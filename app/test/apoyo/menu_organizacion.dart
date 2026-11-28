// Ayudante de pruebas: llega a una pantalla de configuración por el desplegable "Organización" de la barra.

import 'package:flutter_test/flutter_test.dart';

/// Abre "Organización" y elige esa entrada (Departamentos, Feriados o Catálogos).
Future<void> irAOrganizacion(WidgetTester tester, String entrada) async {
  await tester.tap(find.text('Organización'));
  await tester.pumpAndSettle();
  await tester.tap(find.text(entrada));
  await tester.pumpAndSettle();
}
