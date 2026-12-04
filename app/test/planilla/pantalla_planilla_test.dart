// Pruebas de la pantalla Planilla (RRHH): generar, totales y avisos, filtro, detalle por persona, bonos, cierre
// y descarga del CSV. La red es simulada con el contrato de la API; providers y widgets son los reales.

import 'dart:convert';

import 'package:app/planilla/periodo_por_defecto.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../incidencias/apoyo_incidencias.dart';
import 'apoyo_planilla.dart';

Finder _botonGenerar() => find.widgetWithText(FilledButton, 'Generar');

Future<void> _abrirDetalleDeAna(WidgetTester tester) async {
  await tester.tap(find.text('Ana Pérez'));
  await tester.pumpAndSettle();
}

void main() {
  testWidgets('genera_y_muestra_totales_y_avisos', (tester) async {
    final red = RedPlanilla(lista: []);
    await abrirPlanilla(tester, red);

    expect(find.text('Planilla'), findsWidgets);
    expect(find.text('Quincenas'), findsOneWidget);
    expect(find.text('XIII mes'), findsOneWidget);
    expect(find.text('Ingresos'), findsNothing);

    await tester.tap(_botonGenerar());
    await tester.pumpAndSettle();

    final cuerpo = red.cuerpos['POST /api/planillas/quincenas']!;
    final esperado = ultimaQuincenaTerminada(DateTime.now()); // por defecto, la última quincena ya terminada
    expect(cuerpo['anio'], esperado.anio);
    expect(cuerpo['mes'], esperado.mes);
    expect(cuerpo['mitad'], esperado.mitad);

    expect(find.text('Borrador'), findsOneWidget);
    expect(find.text('Ingresos'), findsOneWidget);
    expect(find.text('Descuentos'), findsOneWidget);
    expect(find.text('Deducciones de ley'), findsOneWidget);
    expect(find.text('Neto'), findsOneWidget);
    expect(find.text('B/. 1000.00'), findsOneWidget);
    expect(find.text('B/. 859.06'), findsOneWidget);
    expect(find.textContaining('Sin salario: Beto Soto'), findsOneWidget);
    expect(find.textContaining('Sin departamento: Beto Soto'), findsOneWidget);
    expect(find.textContaining('Neto negativo: Carla Ruiz'), findsOneWidget);
    expect(find.text('Ana Pérez'), findsOneWidget);
    expect(find.text('B/. 389.06'), findsOneWidget);
  });

  testWidgets('abre_el_borrador_aunque_no_sea_el_mas_reciente', (tester) async {
    final red = RedPlanilla(
      lista: [
        resumenJson(id: 9, estado: 'cerrada', etiqueta: '16–30 oct 2026'),
        resumenJson(),
      ],
    );
    await abrirPlanilla(tester, red);

    expect(red.veces('GET /api/planillas/7'), 1);
    expect(find.text('Borrador'), findsOneWidget);
  });

  testWidgets('generar_muestra_el_mensaje_de_la_api', (tester) async {
    final red = RedPlanilla(
      lista: [],
      alGenerar: (_) async =>
          respuestaJson({'error': 'ya_hay_borrador', 'mensaje': 'Ya hay una quincena en borrador.'}, 409),
    );
    await abrirPlanilla(tester, red);

    await tester.tap(_botonGenerar());
    await tester.pumpAndSettle();

    expect(find.text('Ya hay una quincena en borrador.'), findsOneWidget);
  });

  testWidgets('filtra_por_nombre', (tester) async {
    await abrirPlanilla(tester, RedPlanilla());
    final buscador = find.widgetWithText(TextField, 'Buscar por nombre o departamento');

    await tester.enterText(buscador, 'carla');
    await tester.pumpAndSettle();
    expect(find.text('Carla Ruiz'), findsOneWidget);
    expect(find.text('Ana Pérez'), findsNothing);

    await tester.enterText(buscador, 'operaciones');
    await tester.pumpAndSettle();
    expect(find.text('Ana Pérez'), findsOneWidget);
    expect(find.text('Carla Ruiz'), findsNothing);

    await tester.enterText(buscador, 'zzz');
    await tester.pumpAndSettle();
    expect(find.text('Nadie coincide con la búsqueda.'), findsOneWidget);
  });

  testWidgets('detalle_muestra_lineas_y_registros', (tester) async {
    await abrirPlanilla(tester, RedPlanilla());
    await _abrirDetalleDeAna(tester);

    expect(find.text('Horas extra'), findsOneWidget);
    expect(find.text('B/. 21.25'), findsOneWidget);
    expect(find.text('Seguro social'), findsOneWidget);
    expect(find.text('2 registros'), findsOneWidget);
    expect(find.text('05/10/2026'), findsNothing);

    await tester.tap(find.text('2 registros'));
    await tester.pumpAndSettle();
    expect(find.textContaining('05/10/2026'), findsOneWidget);
    expect(find.textContaining('06/10/2026'), findsOneWidget);

    expect(find.text('Productividad'), findsOneWidget);
    expect(find.text('B/. 50.00'), findsOneWidget);
    expect(find.text('Agregar bono'), findsOneWidget);
    expect(find.text('Editar'), findsOneWidget);
    expect(find.text('Quitar'), findsOneWidget);
  });

  testWidgets('detalle_de_quincena_cerrada_muestra_los_registros_de_origen', (tester) async {
    await abrirPlanilla(
      tester,
      RedPlanilla(
        detalle: detalleJson(estado: 'cerrada'),
        lista: [resumenJson(estado: 'cerrada')],
      ),
    );
    await _abrirDetalleDeAna(tester);

    expect(find.text('Neto a recibir'), findsOneWidget);
    expect(find.text('Agregar bono'), findsNothing);
    expect(find.text('2 registros'), findsOneWidget);
    expect(find.textContaining('05/10/2026'), findsNothing);

    await tester.tap(find.text('2 registros'));
    await tester.pumpAndSettle();
    expect(find.textContaining('05/10/2026'), findsOneWidget);
    expect(find.textContaining('06/10/2026'), findsOneWidget);
  });

  testWidgets('el_detalle_en_borrador_no_ofrece_descargar_pdf', (tester) async {
    await abrirPlanilla(tester, RedPlanilla());
    await _abrirDetalleDeAna(tester);

    expect(find.text('Descargar PDF'), findsNothing);
  });

  testWidgets('la_tabla_no_tiene_casillas_y_un_clic_abre_un_solo_detalle', (tester) async {
    await abrirPlanilla(tester, RedPlanilla());

    expect(find.byType(Checkbox), findsNothing);

    await tester.tap(find.text('Ana Pérez'));
    await tester.pumpAndSettle();
    expect(find.byType(AlertDialog), findsOneWidget);
  });

  testWidgets('agregar_bono_recalcula', (tester) async {
    final red = RedPlanilla();
    await abrirPlanilla(tester, red);
    await _abrirDetalleDeAna(tester);
    expect(red.veces('GET /api/planillas/7'), 1);

    await tester.tap(find.text('Agregar bono'));
    await tester.pumpAndSettle();
    await tester.enterText(find.widgetWithText(TextField, 'Concepto'), 'Productividad');
    await tester.enterText(find.widgetWithText(TextField, 'Monto'), '50.00');
    await tester.tap(find.widgetWithText(FilledButton, 'Guardar'));
    await tester.pumpAndSettle();

    expect(red.cuerpos['POST /api/planillas/7/bonos'], {
      'persona_id': 12,
      'concepto': 'Productividad',
      'monto': '50.00',
    });
    // Los totales de la planilla se piden de nuevo: el bono los cambió.
    expect(red.veces('GET /api/planillas/7'), 2);
    expect(find.widgetWithText(FilledButton, 'Guardar'), findsNothing);
  });

  testWidgets('editar_y_quitar_bono_usan_el_id_del_bono', (tester) async {
    final red = RedPlanilla();
    await abrirPlanilla(tester, red);
    await _abrirDetalleDeAna(tester);

    await tester.tap(find.text('Editar'));
    await tester.pumpAndSettle();
    expect(find.widgetWithText(TextField, 'Productividad'), findsOneWidget);
    await tester.enterText(find.widgetWithText(TextField, 'Monto'), '60.00');
    await tester.tap(find.widgetWithText(FilledButton, 'Guardar'));
    await tester.pumpAndSettle();
    expect(red.cuerpos['PUT /api/planillas/7/bonos/3'], {'concepto': 'Productividad', 'monto': '60.00'});

    await tester.tap(find.text('Quitar'));
    await tester.pumpAndSettle();
    expect(red.veces('DELETE /api/planillas/7/bonos/3'), 1);
  });

  testWidgets('bono_invalido_muestra_error', (tester) async {
    final red = RedPlanilla(
      alAgregarBono: (_) async =>
          respuestaJson({'error': 'monto_invalido', 'mensaje': 'El monto debe ser mayor que cero.'}, 400),
    );
    await abrirPlanilla(tester, red);
    await _abrirDetalleDeAna(tester);

    await tester.tap(find.text('Agregar bono'));
    await tester.pumpAndSettle();
    await tester.enterText(find.widgetWithText(TextField, 'Concepto'), 'Productividad');
    await tester.enterText(find.widgetWithText(TextField, 'Monto'), '0');
    await tester.tap(find.widgetWithText(FilledButton, 'Guardar'));
    await tester.pumpAndSettle();

    expect(find.text('El monto debe ser mayor que cero.'), findsOneWidget);
    expect(find.widgetWithText(FilledButton, 'Guardar'), findsOneWidget);
    expect(red.veces('GET /api/planillas/7'), 1);
  });

  testWidgets('cerrar_pide_confirmacion_y_bloquea_cambios', (tester) async {
    late final RedPlanilla red;
    red = RedPlanilla(
      alCerrar: (_) async {
        red.detalle = detalleJson(estado: 'cerrada');
        return respuestaJson(red.detalle);
      },
    );
    await abrirPlanilla(tester, red);

    await tester.tap(find.widgetWithText(FilledButton, 'Cerrar quincena'));
    await tester.pumpAndSettle();
    expect(find.text('¿Cerrar la quincena 1–15 oct 2026?'), findsOneWidget);

    await tester.tap(find.text('Cancelar'));
    await tester.pumpAndSettle();
    expect(red.veces('POST /api/planillas/7/cerrar'), 0);

    await tester.tap(find.widgetWithText(FilledButton, 'Cerrar quincena'));
    await tester.pumpAndSettle();
    await tester.tap(find.widgetWithText(FilledButton, 'Cerrar'));
    await tester.pumpAndSettle();

    expect(red.veces('POST /api/planillas/7/cerrar'), 1);
    expect(find.text('Cerrada'), findsOneWidget);
    expect(find.text('Borrador'), findsNothing);
    expect(find.text('Recalcular'), findsNothing);
    expect(find.text('Cerrar quincena'), findsNothing);
    expect(find.text('Descargar CSV'), findsOneWidget);

    await _abrirDetalleDeAna(tester);
    expect(find.text('Horas extra'), findsOneWidget);
    expect(find.text('Agregar bono'), findsNothing);
    expect(find.text('Editar'), findsNothing);
    expect(find.text('Quitar'), findsNothing);
  });

  testWidgets('cerrar_con_faltan_datos_muestra_la_lista', (tester) async {
    final red = RedPlanilla(
      alCerrar: (_) async => respuestaJson({
        'error': 'faltan_datos',
        'mensaje': 'Faltan datos para cerrar.',
        'detalle': {
          'sin_salario': [personaJson(13, 'Beto Soto')],
          'sin_departamento': [personaJson(13, 'Beto Soto'), personaJson(14, 'Carla Ruiz')],
          'con_bonos_sin_recibo': [personaJson(15, 'Dani Paz')],
        },
      }, 409),
    );
    await abrirPlanilla(tester, red);

    await tester.tap(find.widgetWithText(FilledButton, 'Cerrar quincena'));
    await tester.pumpAndSettle();
    await tester.tap(find.widgetWithText(FilledButton, 'Cerrar'));
    await tester.pumpAndSettle();

    expect(find.text('Faltan datos para cerrar.'), findsOneWidget);
    expect(find.text('Falta salario: Beto Soto'), findsOneWidget);
    expect(find.text('Falta departamento: Beto Soto'), findsOneWidget);
    expect(find.text('Falta departamento: Carla Ruiz'), findsOneWidget);
    expect(find.text('Bono sin recibo: Dani Paz'), findsOneWidget);
  });

  testWidgets('recalcular_pide_la_planilla_de_nuevo', (tester) async {
    final red = RedPlanilla();
    await abrirPlanilla(tester, red);

    await tester.tap(find.widgetWithText(OutlinedButton, 'Recalcular'));
    await tester.pumpAndSettle();

    expect(red.veces('POST /api/planillas/7/recalcular'), 1);
  });

  testWidgets('descargar_csv_usa_guardar_archivo', (tester) async {
    final descargas = await abrirPlanilla(tester, RedPlanilla());

    await tester.tap(find.widgetWithText(OutlinedButton, 'Descargar CSV'));
    await tester.pumpAndSettle();

    final archivo = descargas.guardados.single;
    expect(archivo.nombre, 'planilla-2026-10-01.csv');
    expect(archivo.tipoMime, startsWith('text/csv'));
    expect(archivo.bytes.take(3), [0xEF, 0xBB, 0xBF]);
    final texto = utf8.decode(archivo.bytes.skip(3).toList());
    expect(texto, startsWith('Cedula,Nombre,Departamento,Salario,Dias,'));
    expect(texto, contains('8-123-456,Ana Pérez,Operaciones,880.00,11.00,'));
  });

  testWidgets('error_al_cargar_con_reintentar', (tester) async {
    final red = RedPlanilla(fallasDeLista: 1);
    await abrirPlanilla(tester, red);

    expect(find.text('No se pudo cargar la planilla.'), findsOneWidget);
    expect(find.text('Ingresos'), findsNothing);

    await tester.tap(find.text('Reintentar'));
    await tester.pumpAndSettle();

    expect(find.text('No se pudo cargar la planilla.'), findsNothing);
    expect(find.text('Ingresos'), findsOneWidget);
    expect(red.veces('GET /api/planillas'), 2);
  });

  testWidgets('sin_desbordes_a_360_y_1280_px', (tester) async {
    for (final ancho in [360.0, 1280.0]) {
      final red = RedPlanilla();
      await abrirPlanilla(tester, red, tamano: Size(ancho, 800));
      expect(tester.takeException(), isNull, reason: 'pantalla a $ancho');

      await tocar(tester, find.text('Ana Pérez'));
      expect(find.text('Agregar bono'), findsOneWidget, reason: 'detalle a $ancho');
      expect(tester.takeException(), isNull, reason: 'detalle a $ancho');
      await tocar(tester, find.text('Agregar bono'));
      await tester.pumpAndSettle();
      expect(tester.takeException(), isNull, reason: 'bono a $ancho');
      await tester.pumpWidget(const SizedBox());
    }
  });
}
