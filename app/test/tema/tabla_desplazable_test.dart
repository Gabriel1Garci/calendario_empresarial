// Pruebas de TablaDesplazable: altura mínima, texto cuando no hay filas y ancho completo.

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import 'package:app/tema/tabla_desplazable.dart';

Future<void> _mostrar(
  WidgetTester tester, {
  required List<DataRow> filas,
  String? textoSinFilas,
  double alturaMinima = 0,
}) async {
  tester.view.physicalSize = const Size(1600, 1000);
  tester.view.devicePixelRatio = 1;
  addTearDown(tester.view.reset);
  await tester.pumpWidget(
    MaterialApp(
      home: Scaffold(
        body: SingleChildScrollView(
          child: TablaDesplazable(
            columnas: const [DataColumn(label: Text('Nombre'))],
            filas: filas,
            textoSinFilas: textoSinFilas,
            alturaMinima: alturaMinima,
          ),
        ),
      ),
    ),
  );
}

void main() {
  testWidgets('sin filas muestra el texto vacío y respeta la altura mínima', (tester) async {
    await _mostrar(tester, filas: const [], textoSinFilas: 'Todavía no hay feriados.', alturaMinima: alturaMinimaTabla);

    expect(find.text('Todavía no hay feriados.'), findsOneWidget);
    expect(tester.getSize(find.byType(Card)).height, greaterThanOrEqualTo(alturaMinimaTabla));
  });

  testWidgets('con filas no muestra el texto vacío y llena el ancho', (tester) async {
    await _mostrar(
      tester,
      filas: [
        DataRow(cells: [DataCell(Text('Ana'))]),
      ],
      textoSinFilas: 'Todavía no hay feriados.',
      alturaMinima: alturaMinimaTabla,
    );

    expect(find.text('Todavía no hay feriados.'), findsNothing);
    final tarjeta = tester.widget<Card>(find.byType(Card));
    final margen = tarjeta.margin?.horizontal ?? 8;
    expect(tester.getSize(find.byType(DataTable)).width, tester.getSize(find.byType(Card)).width - margen);
  });
}
