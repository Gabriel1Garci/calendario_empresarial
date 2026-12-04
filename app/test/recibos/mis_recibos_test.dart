// Pruebas de Mis recibos: lista, abrir el recibo, descargar el PDF, el menú por rol y el detalle de RRHH de una
// planilla cerrada (la misma `VistaRecibo`).

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import 'package:app/navegacion/barra_superior.dart';
import 'package:app/navegacion/rutas.dart';

import 'apoyo_recibos.dart';

Future<void> _irAMisRecibos(WidgetTester tester) async {
  await tester.tap(find.text('Planilla'));
  await tester.pumpAndSettle();
  await tester.tap(find.widgetWithText(PopupMenuItem<String>, 'Mis recibos'));
  await tester.pumpAndSettle();
}

void main() {
  testWidgets('mis_recibos_lista_y_abre', (tester) async {
    final red = RedRecibos(rol: 'colaborador');
    await abrirAplicacion(tester, red);
    await _irAMisRecibos(tester);

    expect(find.text('Mis recibos'), findsOneWidget);
    expect(find.text('1–15 oct 2026'), findsOneWidget);
    expect(find.text('B/. 349.06'), findsOneWidget);

    await tester.tap(find.widgetWithText(OutlinedButton, 'Ver'));
    await tester.pumpAndSettle();

    expect(red.veces('GET /api/recibos/7'), 1);
    expect(find.text('Ana Pérez'), findsWidgets);
    expect(find.text('Descargar PDF'), findsOneWidget);
    expect(tester.takeException(), isNull);
  });

  testWidgets('descargar_pdf_usa_guardar_archivo', (tester) async {
    final red = RedRecibos(rol: 'colaborador');
    final app = await abrirAplicacion(tester, red);
    await _irAMisRecibos(tester);
    await tester.tap(find.widgetWithText(OutlinedButton, 'Ver'));
    await tester.pumpAndSettle();

    // La generación del PDF usa bytes reales (fuente y compresión): se espera con tiempo real.
    await tester.runAsync(() async {
      await tester.tap(find.text('Descargar PDF'));
      await Future<void>.delayed(const Duration(seconds: 3));
    });
    await tester.pumpAndSettle();

    expect(app.descargas.guardados, hasLength(1));
    final archivo = app.descargas.guardados.single;
    expect(archivo.nombre, 'recibo-2026-10-01-8-123-456.pdf');
    expect(archivo.tipoMime, 'application/pdf');
    expect(String.fromCharCodes(archivo.bytes.take(4)), '%PDF');
  });

  testWidgets('vista_recibo_con_bonos_y_ajustes', (tester) async {
    await abrirAplicacion(tester, RedRecibos(rol: 'colaborador'));
    await _irAMisRecibos(tester);
    await tester.tap(find.widgetWithText(OutlinedButton, 'Ver'));
    await tester.pumpAndSettle();

    for (final texto in [
      'Gestio Libre S.A.',
      'Productividad',
      'Puntualidad',
      'Ajuste de la quincena 16–30 sep 2026',
      'Seguro social',
      'Neto a recibir',
      'B/. 349.06',
      'Saldo de vacaciones: 12.5 días',
    ]) {
      expect(find.textContaining(texto), findsWidgets, reason: texto);
    }
  });

  test('gerencia_y_admin_sin_mis_recibos', () {
    expect(rolesPorRuta['/recibos'], {'colaborador', 'supervisor', 'rrhh'});
    List<String> rutas(String rol) => [for (final e in entradasMenu(rol)) e.ruta];
    for (final rol in ['colaborador', 'supervisor', 'rrhh']) {
      expect(rutas(rol), contains('/recibos'), reason: rol);
    }
    for (final rol in ['gerencia', 'admin']) {
      expect(rutas(rol), isNot(contains('/recibos')), reason: rol);
    }
  });

  testWidgets('gerencia_y_admin_no_entran_a_recibos', (tester) async {
    for (final rol in ['gerencia', 'admin']) {
      final app = await abrirAplicacion(tester, RedRecibos(rol: rol));
      expect(find.text('Planilla'), findsNothing, reason: rol);
      app.contenedor.read(rutasProvider).go('/recibos');
      await tester.pumpAndSettle();
      expect(find.text('Mis recibos'), findsNothing, reason: rol);
      await tester.pumpWidget(const SizedBox());
    }
  });

  testWidgets('colaborador_ve_el_desplegable_solo_con_mis_recibos', (tester) async {
    await abrirAplicacion(tester, RedRecibos(rol: 'colaborador'));
    await tester.tap(find.text('Planilla'));
    await tester.pumpAndSettle();
    expect(find.widgetWithText(PopupMenuItem<String>, 'Mis recibos'), findsOneWidget);
    expect(find.widgetWithText(PopupMenuItem<String>, 'Planilla quincenal'), findsNothing);
  });

  testWidgets('rrhh_ve_ambas_entradas_y_el_detalle_cerrado_usa_la_vista', (tester) async {
    final red = RedRecibos(quincenaCerrada: true);
    await abrirAplicacion(tester, red);
    await tester.tap(find.text('Planilla'));
    await tester.pumpAndSettle();
    expect(find.widgetWithText(PopupMenuItem<String>, 'Mis recibos'), findsOneWidget);
    expect(find.widgetWithText(PopupMenuItem<String>, 'Planilla quincenal'), findsOneWidget);

    await tester.tap(find.widgetWithText(PopupMenuItem<String>, 'Planilla quincenal'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Ana Pérez'));
    await tester.pumpAndSettle();

    expect(red.veces('GET /api/planillas/7/recibos/12'), 1);
    expect(find.text('Neto a recibir'), findsOneWidget);
    expect(find.text('Descargar PDF'), findsOneWidget);
    expect(find.text('Agregar bono'), findsNothing);
    expect(find.text('1 registro'), findsOneWidget);
    await tester.tap(find.text('1 registro'));
    await tester.pumpAndSettle();
    expect(find.text('Horas extra · 05/10/2026'), findsOneWidget);
  });

  testWidgets('mis_recibos_muestra_los_registros_de_origen_al_desplegar', (tester) async {
    await abrirAplicacion(tester, RedRecibos(rol: 'colaborador'));
    await _irAMisRecibos(tester);
    await tester.tap(find.widgetWithText(OutlinedButton, 'Ver'));
    await tester.pumpAndSettle();

    expect(find.text('Horas extra · 05/10/2026'), findsNothing);
    await tester.tap(find.text('1 registro'));
    await tester.pumpAndSettle();
    expect(find.text('Horas extra · 05/10/2026'), findsOneWidget);
  });

  testWidgets('sin_desbordes_a_360_y_1280_px', (tester) async {
    for (final ancho in [360.0, 1280.0]) {
      final red = RedRecibos(rol: 'colaborador');
      await abrirAplicacion(tester, red, tamano: Size(ancho, 800));
      if (ancho < 960) {
        await tester.tap(find.byTooltip('Menú'));
        await tester.pumpAndSettle();
        await tester.tap(find.widgetWithText(PopupMenuItem<String>, 'Mis recibos'));
      } else {
        await _irAMisRecibos(tester);
      }
      await tester.pumpAndSettle();
      expect(tester.takeException(), isNull, reason: 'lista a $ancho');
      await tester.tap(find.widgetWithText(OutlinedButton, 'Ver'));
      await tester.pumpAndSettle();
      expect(tester.takeException(), isNull, reason: 'recibo a $ancho');
      await tester.pumpWidget(const SizedBox());
    }
  });
}
