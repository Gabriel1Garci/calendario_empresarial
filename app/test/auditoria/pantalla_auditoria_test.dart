// Pruebas de la pantalla Auditoría contra el contrato (§2 y §3): tabla, Sistema, detalle, filtros, paginación, vacío.

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';

import '../incidencias/apoyo_incidencias.dart';
import 'apoyo_auditoria.dart';

/// Elige una opción de un desplegable: se abre tocando el texto que muestra ahora (su opción actual).
Future<void> elegirOpcion(WidgetTester tester, String textoActual, String opcion) async {
  await tester.tap(find.text(textoActual));
  await tester.pumpAndSettle();
  await tester.tap(find.text(opcion).last);
  await tester.pumpAndSettle();
}

void main() {
  testWidgets('tabla con columnas del contrato y hora de Panamá', (tester) async {
    await abrirAuditoriaComo(
      tester,
      'rrhh',
      alEventos: (_) => respuestaJson(
        paginaJson([
          eventoJson(enNombreDe: {'id': 12, 'nombre_completo': 'Ana Pérez'}),
        ]),
      ),
    );

    expect(find.text('Auditoría'), findsWidgets);
    for (final columna in ['Fecha y hora', 'Acción', 'Tipo', 'Quién', 'A nombre de', 'IP', 'Detalle']) {
      // "Tipo" también es la etiqueta del filtro.
      expect(
        find.descendant(of: find.byType(DataTable), matching: find.text(columna)),
        findsOneWidget,
        reason: columna,
      );
    }
    expect(find.text('05/12/2026 09:22'), findsOneWidget);
    expect(find.text('Solicitud aprobada'), findsOneWidget);
    expect(find.text('Solicitudes'), findsWidgets); // columna Tipo y opción del filtro cerrado no se cuentan
    expect(find.text('Rosa Recursos'), findsOneWidget);
    expect(find.text('Recursos Humanos'), findsOneWidget);
    expect(find.text('Ana Pérez'), findsOneWidget);
    expect(find.text('127.0.0.1'), findsOneWidget);
    expect(find.text('Ver'), findsOneWidget);
    expect(tester.takeException(), isNull);
  });

  testWidgets('actor null se muestra Sistema y categoría desconocida Otros', (tester) async {
    await abrirAuditoriaComo(
      tester,
      'admin',
      alEventos: (_) => respuestaJson(
        paginaJson([eventoJson(actor: null, categoria: 'otros', accion: 'cosa_rara', accionTexto: 'cosa_rara')]),
      ),
    );
    expect(find.text('Sistema'), findsOneWidget);
    expect(find.text('Otros'), findsOneWidget);
    expect(find.text('cosa_rara'), findsOneWidget);
  });

  testWidgets('Ver abre el diálogo con Antes y Después por clave', (tester) async {
    await abrirAuditoriaComo(
      tester,
      'rrhh',
      alEventos: (_) => respuestaJson(
        paginaJson([
          eventoJson(
            valorAnterior: {'estado': 'pendiente_rrhh', 'solo_antes': 7},
            valorNuevo: {
              'estado': 'aprobada',
              'solo_despues': {'a': 1},
              'html': '<b>hola</b>',
            },
          ),
        ]),
      ),
    );

    await tester.tap(find.text('Ver'));
    await tester.pumpAndSettle();

    expect(find.byType(AlertDialog), findsOneWidget);
    expect(find.descendant(of: find.byType(AlertDialog), matching: find.text('Solicitud aprobada')), findsOneWidget);
    expect(find.text('Antes'), findsOneWidget);
    expect(find.text('Después'), findsOneWidget);
    for (final texto in ['estado', 'pendiente_rrhh', 'aprobada', 'solo_antes', '7', 'solo_despues', '{"a":1}']) {
      expect(find.text(texto), findsOneWidget, reason: texto);
    }
    expect(find.text('<b>hola</b>'), findsOneWidget); // texto plano, no marcado

    // Una clave que está en un solo lado deja vacía la celda del otro.
    List<String> celdas(String clave) {
      final fila = tester
          .widget<Table>(find.descendant(of: find.byType(AlertDialog), matching: find.byType(Table)))
          .children
          .firstWhere((f) => ((f.children.first as Padding).child as Text).data == clave);
      return [for (final c in fila.children) ((c as Padding).child as Text).data!];
    }

    expect(celdas('solo_antes'), ['solo_antes', '7', '']);
    expect(celdas('solo_despues'), ['solo_despues', '', '{"a":1}']);

    // Cuatro claves, tres columnas, más el encabezado.
    final tabla = tester.widget<Table>(find.descendant(of: find.byType(AlertDialog), matching: find.byType(Table)));
    expect(tabla.children.length, 5);

    await tester.tap(find.text('Cerrar'));
    await tester.pumpAndSettle();
    expect(find.byType(AlertDialog), findsNothing);
  });

  testWidgets('un valor que no es objeto se muestra en una sola fila', (tester) async {
    await abrirAuditoriaComo(
      tester,
      'rrhh',
      alEventos: (_) => respuestaJson(paginaJson([eventoJson(valorAnterior: null, valorNuevo: 'texto suelto')])),
    );
    await tester.tap(find.text('Ver'));
    await tester.pumpAndSettle();
    final tabla = tester.widget<Table>(find.descendant(of: find.byType(AlertDialog), matching: find.byType(Table)));
    expect(tabla.children.length, 2);
    expect(find.text('texto suelto'), findsOneWidget);
  });

  testWidgets('sin valores no hay botón Ver', (tester) async {
    await abrirAuditoriaComo(
      tester,
      'rrhh',
      alEventos: (_) => respuestaJson(paginaJson([eventoJson(valorAnterior: null, valorNuevo: null)])),
    );
    expect(find.text('Ver'), findsNothing);
  });

  testWidgets('cambiar un filtro pide con sus parámetros y vuelve a la página 1', (tester) async {
    final peticiones = <http.Request>[];
    await abrirAuditoriaComo(
      tester,
      'rrhh',
      peticiones: peticiones,
      alEventos: (p) => respuestaJson(
        paginaJson([eventoJson()], pagina: int.parse(p.url.queryParameters['pagina']!), totalPaginas: 3),
      ),
    );
    Iterable<Map<String, String>> pedidos() =>
        peticiones.where((p) => p.url.path == '/api/auditoria').map((p) => p.url.queryParameters);
    expect(pedidos().last, {'pagina': '1'});

    await tester.tap(find.text('Siguiente'));
    await tester.pumpAndSettle();
    expect(pedidos().last, {'pagina': '2'});

    await elegirOpcion(tester, 'Todos los tipos', 'Planilla');
    expect(pedidos().last, {'pagina': '1', 'tipo': 'planilla'});

    await tester.tap(find.text('Siguiente'));
    await tester.pumpAndSettle();
    await elegirOpcion(tester, 'Todas las personas', 'Ana Pérez');
    expect(pedidos().last, {'pagina': '1', 'tipo': 'planilla', 'persona_id': '12'});

    // Desde: el selector abre en el mes de hoy; se elige el día 1.
    await tester.tap(find.text('Siguiente'));
    await tester.pumpAndSettle();
    await tester.tap(find.widgetWithText(TextFormField, 'Desde'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('1').last);
    await tester.tap(find.text('OK'));
    await tester.pumpAndSettle();
    final hoy = DateTime.now();
    final primero = '${hoy.year}-${hoy.month.toString().padLeft(2, '0')}-01';
    expect(pedidos().last, {'pagina': '1', 'tipo': 'planilla', 'persona_id': '12', 'desde': primero});
  });

  testWidgets('Limpiar filtros quita todo y vuelve a pedir sin parámetros', (tester) async {
    final peticiones = <http.Request>[];
    await abrirAuditoriaComo(tester, 'rrhh', peticiones: peticiones);
    expect(tester.widget<TextButton>(find.widgetWithText(TextButton, 'Limpiar filtros')).onPressed, isNull);

    await elegirOpcion(tester, 'Todos los tipos', 'Saldo');
    await tester.tap(find.text('Limpiar filtros'));
    await tester.pumpAndSettle();

    expect(peticiones.where((p) => p.url.path == '/api/auditoria').last.url.queryParameters, {'pagina': '1'});
    expect(find.text('Todos los tipos'), findsOneWidget);
  });

  testWidgets('Anterior, Siguiente y Página X de Y', (tester) async {
    await abrirAuditoriaComo(
      tester,
      'rrhh',
      alEventos: (p) => respuestaJson(
        paginaJson([eventoJson()], pagina: int.parse(p.url.queryParameters['pagina']!), totalPaginas: 2),
      ),
    );
    expect(find.text('Página 1 de 2'), findsOneWidget);
    expect(tester.widget<TextButton>(find.widgetWithText(TextButton, 'Anterior')).onPressed, isNull);

    await tester.tap(find.text('Siguiente'));
    await tester.pumpAndSettle();
    expect(find.text('Página 2 de 2'), findsOneWidget);
    expect(tester.widget<TextButton>(find.widgetWithText(TextButton, 'Siguiente')).onPressed, isNull);

    await tester.tap(find.text('Anterior'));
    await tester.pumpAndSettle();
    expect(find.text('Página 1 de 2'), findsOneWidget);
  });

  testWidgets('sin eventos muestra el aviso', (tester) async {
    await abrirAuditoriaComo(tester, 'rrhh', alEventos: (_) => respuestaJson(paginaJson([], totalPaginas: 0)));
    expect(find.text('No hay eventos con estos filtros.'), findsOneWidget);
    expect(find.text('Siguiente'), findsNothing);
  });

  testWidgets('si falla la lista de personas el filtro sigue y se avisa', (tester) async {
    await abrirAuditoriaComo(tester, 'rrhh', alPersonas: (_) => respuestaJson({'error': 'x', 'mensaje': 'm'}, 500));
    expect(find.text('No se pudo cargar la lista de personas.'), findsOneWidget);
    expect(find.text('Todas las personas'), findsOneWidget);
    expect(find.text('Solicitud aprobada'), findsOneWidget);
  });

  testWidgets('un error de la API se muestra con Reintentar', (tester) async {
    var intentos = 0;
    await abrirAuditoriaComo(
      tester,
      'rrhh',
      alEventos: (_) => ++intentos == 1
          ? respuestaJson({'error': 'x', 'mensaje': 'Fallo de prueba'}, 500)
          : respuestaJson(paginaJson([eventoJson()])),
    );
    expect(find.text('Fallo de prueba'), findsOneWidget);
    await tester.tap(find.text('Reintentar'));
    await tester.pumpAndSettle();
    expect(find.text('Solicitud aprobada'), findsOneWidget);
  });
}
