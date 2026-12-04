// Pruebas de la pestaña XIII mes de Planilla: generar una partida, avisar de quincenas abiertas, cerrar y CSV.

import 'dart:convert';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import 'package:app/auth/sesion.dart';
import 'package:app/descargas/guardar_archivo.dart';
import 'package:app/planilla/pantalla_planilla.dart';

import '../planilla/apoyo_planilla.dart';
import 'apoyo_recibos.dart';

Future<GuardarArchivoFalso> _abrirDecimo(
  WidgetTester tester,
  RedRecibos red, {
  Size tamano = const Size(1280, 900),
}) async {
  tester.view.physicalSize = tamano;
  tester.view.devicePixelRatio = 1;
  addTearDown(tester.view.reset);
  final descargas = GuardarArchivoFalso();
  final contenedor = ProviderContainer(
    overrides: [
      httpClienteProvider.overrideWithValue(red.cliente),
      guardarArchivoProvider.overrideWithValue(descargas),
    ],
  );
  addTearDown(contenedor.dispose);
  await contenedor.read(sesionProvider.future);
  await tester.pumpWidget(
    UncontrolledProviderScope(
      container: contenedor,
      child: const MaterialApp(home: PantallaPlanilla()),
    ),
  );
  await tester.pumpAndSettle();
  await tester.tap(find.text('XIII mes'));
  await tester.pumpAndSettle();
  return descargas;
}

void main() {
  testWidgets('pestana_decimo_genera_y_avisa_quincenas_abiertas', (tester) async {
    final red = RedRecibos(
      decimos: [],
      decimoDetalle: decimoDetalleJson(sinCerrar: ['1–15 dic 2026']),
    );
    await _abrirDecimo(tester, red);

    expect(find.text('Partida'), findsOneWidget);
    expect(find.text('Aún no hay partidas. Elige el período y pulsa Generar.'), findsOneWidget);

    await tester.tap(find.text('1.ª partida'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('3.ª partida').last);
    await tester.pumpAndSettle();
    await tester.tap(find.widgetWithText(FilledButton, 'Generar'));
    await tester.pumpAndSettle();

    expect(red.cuerpos['POST /api/planillas/decimo'], {'anio': DateTime.now().year, 'partida': 3});
    expect(find.text('Quincenas sin cerrar: 1–15 dic 2026'), findsOneWidget);
    expect(find.text('Ana Pérez'), findsOneWidget);
    expect(find.text('Borrador'), findsOneWidget);
    expect(find.widgetWithText(FilledButton, 'Cerrar partida'), findsOneWidget);
    expect(find.text('Agregar bono'), findsNothing);
    expect(find.text('B/. 247.34'), findsWidgets);
  });

  testWidgets('decimo_cierra_con_confirmacion_y_descarga_csv', (tester) async {
    final red = RedRecibos();
    final descargas = await _abrirDecimo(tester, red);

    await tester.tap(find.widgetWithText(OutlinedButton, 'Descargar CSV'));
    await tester.pumpAndSettle();
    expect(descargas.guardados.single.nombre, 'planilla-xiii-2026-08-16.csv');
    expect(utf8.decode(descargas.guardados.single.bytes), contains('XIII mes'));

    await tester.tap(find.widgetWithText(FilledButton, 'Cerrar partida'));
    await tester.pumpAndSettle();
    expect(find.text('¿Cerrar XIII mes – 3.ª partida 2026?'), findsOneWidget);
    await tester.tap(find.widgetWithText(FilledButton, 'Cerrar'));
    await tester.pumpAndSettle();

    expect(red.veces('POST /api/planillas/9/cerrar'), 1);
    expect(find.text('Cerrada'), findsOneWidget);
    expect(find.text('Cerrar partida'), findsNothing);
  });

  testWidgets('detalle_de_decimo_muestra_la_vista_sin_bonos', (tester) async {
    await _abrirDecimo(tester, RedRecibos(reciboDecimo: reciboDecimoJson(estado: 'borrador')));
    await tester.tap(find.text('Ana Pérez'));
    await tester.pumpAndSettle();

    expect(find.text('Devengado por quincena'), findsOneWidget);
    expect(find.text('estimado'), findsNWidgets(2));
    expect(find.text('Agregar bono'), findsNothing);
    expect(find.text('Descargar PDF'), findsNothing);
  });

  testWidgets('descargar_pdf_solo_si_la_partida_esta_cerrada', (tester) async {
    await _abrirDecimo(
      tester,
      RedRecibos(
        decimoDetalle: decimoDetalleJson(estado: 'cerrada'),
        decimos: [resumenDecimoJson(estado: 'cerrada')],
        reciboDecimo: reciboDecimoJson(),
      ),
    );
    await tester.tap(find.text('Ana Pérez'));
    await tester.pumpAndSettle();

    expect(find.text('Descargar PDF'), findsOneWidget);
  });

  testWidgets('decimo_a_360_y_1280_px_sin_desbordes', (tester) async {
    for (final ancho in [360.0, 1280.0]) {
      await _abrirDecimo(tester, RedRecibos(), tamano: Size(ancho, 800));
      expect(tester.takeException(), isNull, reason: 'pestana a $ancho');
      await tester.tap(find.text('Ana Pérez'));
      await tester.pumpAndSettle();
      expect(tester.takeException(), isNull, reason: 'recibo a $ancho');
      await tester.pumpWidget(const SizedBox());
    }
  });
}
