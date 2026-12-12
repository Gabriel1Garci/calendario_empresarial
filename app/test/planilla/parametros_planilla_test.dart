// Pruebas de la sección "Parámetros de planilla" de Catálogos: se muestran y piden porcentajes, se envían fracciones.

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import 'package:app/auth/sesion.dart';
import 'package:app/catalogos/pantalla_catalogos.dart';
import 'package:app/empresa/nombre_empresa.dart';

import '../incidencias/apoyo_incidencias.dart';
import 'apoyo_planilla.dart';

Future<void> _abrirParametros(WidgetTester tester, RedPlanilla red) async {
  tester.view.physicalSize = const Size(1280, 1600);
  tester.view.devicePixelRatio = 1;
  addTearDown(tester.view.reset);
  final contenedor = ProviderContainer(overrides: [httpClienteProvider.overrideWithValue(red.cliente)]);
  addTearDown(contenedor.dispose);
  await contenedor.read(sesionProvider.future);
  await tester.pumpWidget(
    UncontrolledProviderScope(
      container: contenedor,
      child: MaterialApp(home: PantallaCatalogos()),
    ),
  );
  await tester.pumpAndSettle();
  await tester.tap(find.text('Parámetros de planilla'));
  await tester.pumpAndSettle();
}

Finder _campo(String etiqueta) => find.widgetWithText(TextFormField, etiqueta);

Future<void> _guardar(WidgetTester tester) async {
  await tester.ensureVisible(find.widgetWithText(FilledButton, 'Guardar parámetros'));
  await tester.tap(find.widgetWithText(FilledButton, 'Guardar parámetros'));
  await tester.pumpAndSettle();
}

void main() {
  testWidgets('parametros_guardan_y_validan', (tester) async {
    final red = RedPlanilla();
    await _abrirParametros(tester, red);

    // Se muestran como porcentaje y no aparecen los días por mes ni por quincena.
    expect(tester.widget<TextFormField>(_campo('Seguro social (CSS) %')).controller!.text, '9.75');
    expect(tester.widget<TextFormField>(_campo('Seguro educativo %')).controller!.text, '1.25');
    expect(find.textContaining('Días por'), findsNothing);

    // Un valor que no es número no se envía.
    await tester.enterText(_campo('Seguro social (CSS) %'), 'abc');
    await _guardar(tester);
    expect(red.veces('PUT /api/catalogos/planilla'), 0);
    expect(find.text('Escribe un número válido.'), findsOneWidget);

    await tester.enterText(_campo('Seguro social (CSS) %'), '10');
    await _guardar(tester);

    final cuerpo = red.cuerpos['PUT /api/catalogos/planilla']!;
    expect(cuerpo['porcentaje_css'], '0.1');
    expect(cuerpo['porcentaje_seguro_educativo'], '0.0125');
    expect(cuerpo['porcentaje_css_decimo'], '0.0725');
    expect(cuerpo['dias_por_mes'], '30');
    expect(cuerpo['dias_por_quincena'], '15');
    expect(cuerpo['meses_proyeccion_isr'], '13');
    expect((cuerpo['tabla_isr'] as List)[1], {'desde': '11000', 'hasta': '50000', 'base': '0', 'porcentaje': '0.15'});
    expect((cuerpo['tabla_isr'] as List)[2], {'desde': '50000', 'hasta': null, 'base': '5850', 'porcentaje': '0.25'});
    expect(cuerpo['empresa_nombre'], 'Gestio Libre S.A.');
    expect(find.text('Parámetros guardados.'), findsOneWidget);
  });

  testWidgets('guardar_con_exito_vuelve_a_pedir_el_nombre_de_la_empresa', (tester) async {
    final red = RedPlanilla();
    tester.view.physicalSize = const Size(1280, 1600);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    final contenedor = ProviderContainer(overrides: [httpClienteProvider.overrideWithValue(red.cliente)]);
    addTearDown(contenedor.dispose);
    await contenedor.read(sesionProvider.future);
    // La barra es quien observa el nombre; aquí un oyente hace su papel.
    contenedor.listen(nombreEmpresaProvider, (_, _) {});
    await tester.pumpWidget(
      UncontrolledProviderScope(
        container: contenedor,
        child: MaterialApp(home: PantallaCatalogos()),
      ),
    );
    await tester.pumpAndSettle();
    await tester.tap(find.text('Parámetros de planilla'));
    await tester.pumpAndSettle();
    expect(red.veces('GET /api/empresa'), 1);

    await _guardar(tester);

    expect(find.text('Parámetros guardados.'), findsOneWidget);
    expect(red.veces('GET /api/empresa'), 2);
  });

  testWidgets('parametros_muestra_el_error_de_la_api', (tester) async {
    final red = RedPlanilla(
      alGuardarParametros: (_) async =>
          respuestaJson({'error': 'configuracion_invalida', 'mensaje': 'El tramo del ISR no es continuo.'}, 400),
    );
    await _abrirParametros(tester, red);

    await _guardar(tester);

    expect(find.text('El tramo del ISR no es continuo.'), findsOneWidget);
    expect(find.text('Parámetros guardados.'), findsNothing);
  });
}
