// Pruebas de la tabla de incidencias: textos largos recortados y comentario visible.

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import 'package:app/incidencias/incidencias_api.dart';
import 'package:app/incidencias/tabla_incidencias.dart';

import 'apoyo_incidencias.dart';

Future<void> _abrir(WidgetTester tester, List<Incidencia> lista) async {
  tester.view.physicalSize = const Size(1280, 800);
  tester.view.devicePixelRatio = 1;
  addTearDown(tester.view.reset);
  await tester.pumpWidget(
    MaterialApp(
      home: Scaffold(
        body: SingleChildScrollView(
          child: TablaIncidencias(incidencias: lista, textoVacio: 'Vacío'),
        ),
      ),
    ),
  );
  await tester.pumpAndSettle();
}

void main() {
  testWidgets('motivo_y_comentario_largos_no_ensanchan_la_tabla', (tester) async {
    final largo = 'm' * 300;
    final nota = 'c' * 300;
    await _abrir(tester, [Incidencia.fromJson(incidenciaJson(motivo: largo, comentario: nota))]);

    expect(tester.takeException(), isNull);
    expect(tester.getSize(find.text(largo)).width, lessThanOrEqualTo(300));
    expect(tester.getSize(find.text(nota)).width, lessThanOrEqualTo(300));
    expect(find.byTooltip(largo), findsOneWidget);
    expect(find.byTooltip(nota), findsOneWidget);
  });

  testWidgets('muestra_el_comentario', (tester) async {
    await _abrir(tester, [
      Incidencia.fromJson(incidenciaJson(comentario: 'Con certificado')),
      Incidencia.fromJson(incidenciaJson(id: 2)),
    ]);

    expect(find.text('Con certificado'), findsOneWidget);
    expect(
      tester.getTopLeft(find.text('Con certificado')).dy,
      greaterThan(tester.getTopLeft(find.text('Enfermedad').first).dy),
    );
  });
}
