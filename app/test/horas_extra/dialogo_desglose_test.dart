// Pruebas del diálogo de desglose: tramos, factores, tope, monto, total y advertencias.

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import 'package:app/horas_extra/dialogo_desglose.dart';
import 'package:app/horas_extra/horas_extra_api.dart';

import 'apoyo_horas_extra.dart';

Future<void> _abrir(WidgetTester tester, Map<String, Object?> json, {Size tamano = const Size(1280, 800)}) async {
  tester.view.physicalSize = tamano;
  tester.view.devicePixelRatio = 1;
  addTearDown(tester.view.reset);
  await tester.pumpWidget(
    MaterialApp(home: DialogoDesglose(registro: HorasExtra.fromJson(json))),
  );
  await tester.pumpAndSettle();
}

void main() {
  testWidgets('desglose_muestra_tramos_total_y_advertencia', (tester) async {
    const aviso = 'Se superó el tope legal del art. 36: 1 h llevan recargo adicional.';
    await _abrir(
      tester,
      horasExtraJson(
        estado: 'confirmada',
        desglose: desgloseJson(
          tramos: [
            tramoJson(),
            tramoJson(
              fecha: '2027-03-09',
              inicio: '2027-03-09T22:00:00',
              fin: '2027-03-10T00:00:00',
              horas: '2',
              periodo: 'nocturno',
              tipoDia: 'feriado',
              factor33: '1.5',
              factorTotal: '2.25',
              excede: true,
              monto: '15',
            ),
          ],
          advertencias: [aviso],
        ),
      ),
    );

    expect(find.text('Desglose de horas extra'), findsOneWidget);
    for (final columna in ['Fecha', 'Horario', 'Período', 'Tipo de día', 'Horas', 'Factor art. 33', 'Factor total', 'Tope', 'Monto']) {
      expect(find.text(columna), findsOneWidget, reason: columna);
    }
    expect(find.text('08/03/2027'), findsOneWidget);
    expect(find.text('17:00 – 18:00'), findsOneWidget);
    expect(find.text('Diurno'), findsOneWidget);
    expect(find.text('Laborable'), findsOneWidget);
    expect(find.text('1.25'), findsNWidgets(2));
    expect(find.text('B/. 6.25'), findsOneWidget);
    expect(find.text('22:00 – 00:00'), findsOneWidget);
    expect(find.text('Nocturno'), findsOneWidget);
    expect(find.text('Feriado'), findsOneWidget);
    expect(find.text('2.25'), findsOneWidget);
    expect(find.text('Excede el tope'), findsOneWidget);
    // Total: 3 h y 21.25.
    expect(find.text('Total'), findsOneWidget);
    expect(find.text('3 h'), findsOneWidget);
    expect(find.text('B/. 21.25'), findsOneWidget);
    expect(find.text(aviso), findsOneWidget);
    expect(tester.takeException(), isNull);
  });

  testWidgets('sin_monto_muestra_guion', (tester) async {
    await _abrir(
      tester,
      horasExtraJson(
        desglose: desgloseJson(tramos: [tramoJson(monto: null)], totalHoras: '1', totalMonto: null),
      ),
    );

    // Un guion en el tramo y otro en el total.
    expect(find.text('—'), findsNWidgets(2));
    expect(find.textContaining('B/.'), findsNothing);
  });

  testWidgets('las_horas_decimales_se_muestran_tal_cual', (tester) async {
    await _abrir(
      tester,
      horasExtraJson(desglose: desgloseJson(tramos: [tramoJson(horas: '2.5')], totalHoras: '2.5', totalMonto: '10')),
    );

    expect(find.text('2.5 h'), findsOneWidget);
  });

  testWidgets('en_pantalla_angosta_se_desplaza_sin_desbordes', (tester) async {
    await _abrir(tester, horasExtraJson(), tamano: const Size(360, 640));

    expect(tester.takeException(), isNull);
    expect(find.text('Total'), findsOneWidget);
  });

  testWidgets('el_boton_cerrar_cierra_el_dialogo', (tester) async {
    tester.view.physicalSize = const Size(1280, 800);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    await tester.pumpWidget(
      MaterialApp(
        home: Builder(
          builder: (context) => TextButton(
            onPressed: () => showDialog<void>(
              context: context,
              builder: (_) => DialogoDesglose(registro: HorasExtra.fromJson(horasExtraJson())),
            ),
            child: const Text('Abrir'),
          ),
        ),
      ),
    );
    await tester.tap(find.text('Abrir'));
    await tester.pumpAndSettle();
    expect(find.text('Desglose de horas extra'), findsOneWidget);

    await tester.tap(find.text('Cerrar'));
    await tester.pumpAndSettle();
    expect(find.text('Desglose de horas extra'), findsNothing);
  });
}
