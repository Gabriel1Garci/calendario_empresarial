// Pruebas de la pantalla Panel de Gerencia contra el contrato (§1 y §3): tarjetas, secciones, filtros, vacíos y error.

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';

import '../incidencias/apoyo_incidencias.dart';
import 'apoyo_gerencia.dart';

void main() {
  testWidgets('muestra tarjetas y las cinco secciones con los textos del contrato', (tester) async {
    await abrirPanelComo(tester, 'gerencia');

    expect(find.text('Panel de Gerencia'), findsWidgets);
    // Tarjetas: el título y su número.
    expect(find.text('Solicitudes pendientes'), findsOneWidget);
    expect(find.text('5'), findsOneWidget);
    expect(find.text('2 con más de 2 días'), findsOneWidget);
    expect(find.text('Saldo mayor a 30 días'), findsOneWidget);
    expect(find.text('Saldo negativo'), findsNWidgets(2)); // tarjeta y lista

    // Fuera hoy.
    expect(find.text('Fuera hoy'), findsNWidgets(2)); // tarjeta y sección
    expect(find.text('Ana Pérez, Beto Ruiz'), findsOneWidget);
    expect(find.text('Carla Díaz'), findsOneWidget);

    // Ranking.
    expect(find.text('Ranking por persona'), findsOneWidget);
    for (final columna in [
      'Persona',
      'Departamento',
      'Ausencias justificadas',
      'Ausencias injustificadas',
      'Tardanzas',
      'Minutos de tardanza',
      'Días de permiso',
      'Horas de permiso',
    ]) {
      expect(find.text(columna), findsWidgets, reason: columna);
    }
    expect(find.text('75'), findsOneWidget);
    expect(find.text('3.50'), findsOneWidget);

    // Horas extra: el monto con B/.
    expect(find.text('Horas extra por departamento'), findsOneWidget);
    expect(find.text('B/. 180.25'), findsOneWidget);
    expect(find.text('12.50'), findsOneWidget);

    // Saldos.
    expect(find.text('Saldos de vacaciones'), findsOneWidget);
    expect(find.text('Más de 30 días'), findsOneWidget);
    expect(find.text('34.50'), findsOneWidget);
    expect(find.text('-2.00'), findsOneWidget);

    // Solicitudes con más de 2 días: tipo y estado en español, fecha en hora de Panamá (UTC-5).
    expect(find.text('Solicitudes con más de 2 días'), findsOneWidget);
    expect(find.text('Vacaciones'), findsWidgets);
    expect(find.text('Permiso por horas'), findsOneWidget);
    expect(find.text('Pendiente RRHH'), findsOneWidget);
    expect(find.text('Pendiente supervisor'), findsOneWidget);
    expect(find.text('01/12/2026 08:00'), findsOneWidget);
    expect(find.text('02/12/2026 15:30'), findsOneWidget);
    expect(tester.takeException(), isNull);
  });

  testWidgets('un departamento nulo se muestra como Sin departamento en ranking y saldos', (tester) async {
    await abrirPanelComo(tester, 'gerencia');

    // Ranking: "Sin Depto" no tiene departamento. Saldos: "Fito Sin" tampoco.
    expect(find.text('Sin departamento'), findsOneWidget);
    expect(find.text('Fito Sin · Sin departamento'), findsOneWidget);
  });

  testWidgets('las tarjetas cuentan personas únicas de Fuera hoy', (tester) async {
    await abrirPanelComo(tester, 'rrhh');

    // Ana, Beto y Carla: 3 personas fuera; 1 con más de 30; 2 con saldo negativo.
    final numeros = [for (final t in tester.widgetList<Text>(find.byKey(const Key('numero_tarjeta')))) t.data];
    expect(numeros, ['3', '5', '1', '3']);
  });

  testWidgets('cambiar Departamento, Año o Mes vuelve a pedir con esos parámetros', (tester) async {
    final peticiones = <http.Request>[];
    await abrirPanelComo(
      tester,
      'gerencia',
      peticiones: peticiones,
      alPanel: (p) {
        final mes = int.tryParse(p.url.queryParameters['mes'] ?? '') ?? 11;
        final anio = int.tryParse(p.url.queryParameters['anio'] ?? '') ?? 2026;
        return respuestaJson(panelJson(anio: anio, mes: mes));
      },
    );
    List<Map<String, String>> pedidos() => [
      for (final p in peticiones)
        if (p.url.path == '/api/gerencia/panel') p.url.queryParameters,
    ];
    expect(pedidos(), [<String, String>{}]);

    Future<void> elegir(String desplegable, String opcion) async {
      await tester.tap(find.text(desplegable).first);
      await tester.pumpAndSettle();
      await tester.tap(find.text(opcion).last);
      await tester.pumpAndSettle();
    }

    await elegir('Departamento', 'Ventas');
    expect(pedidos().last, {'departamento_id': '4'});

    await elegir('Mes', 'Octubre');
    expect(pedidos().last, {'departamento_id': '4', 'anio': '2026', 'mes': '10'});

    await elegir('Año', '2025');
    expect(pedidos().last, {'departamento_id': '4', 'anio': '2025', 'mes': '10'});

    await elegir('Departamento', 'Todos los departamentos');
    expect(pedidos().last, {'anio': '2025', 'mes': '10'});
  });

  testWidgets('textos de secciones vacías', (tester) async {
    await abrirPanelComo(tester, 'gerencia', alPanel: (_) => respuestaJson(panelVacioJson()));

    expect(find.text('Nadie está fuera hoy.'), findsOneWidget);
    expect(find.text('Sin registros en el período.'), findsOneWidget);
    expect(find.text('Sin horas extra pagadas en el período.'), findsOneWidget);
    expect(find.text('Nadie tiene más de 30 días.'), findsOneWidget);
    expect(find.text('Nadie tiene saldo negativo.'), findsOneWidget);
    expect(find.text('No hay solicitudes con más de 2 días.'), findsOneWidget);
    expect(tester.takeException(), isNull);
  });

  testWidgets('en pantalla angosta las tarjetas pasan a 2 x 2 sin desbordar', (tester) async {
    await abrirPanelComo(tester, 'gerencia', tamano: const Size(600, 1600));

    final arriba = tester.getTopLeft(find.text('Fuera hoy').first).dy;
    final otra = tester.getTopLeft(find.text('Solicitudes pendientes')).dy;
    final tercera = tester.getTopLeft(find.text('Saldo mayor a 30 días')).dy;
    expect(otra, arriba);
    expect(tercera, greaterThan(arriba));
    expect(tester.takeException(), isNull);
  });

  testWidgets('error con reintento', (tester) async {
    var llamadas = 0;
    await abrirPanelComo(
      tester,
      'gerencia',
      alPanel: (_) {
        llamadas++;
        return llamadas == 1
            ? respuestaJson({'error': 'periodo_invalido', 'mensaje': 'El período no es válido.'}, 400)
            : respuestaJson(panelJson());
      },
    );

    expect(find.text('El período no es válido.'), findsOneWidget);
    await tester.tap(find.widgetWithText(TextButton, 'Reintentar'));
    await tester.pumpAndSettle();

    expect(llamadas, 2);
    expect(find.text('Ranking por persona'), findsOneWidget);
  });
}
