// Pruebas de lo que cambia por rol en Ausencias y tardanzas: RRHH (registrar para otro y decidir), supervisor
// (su departamento en solo lectura) y quienes no entran (Gerencia y Admin).

import 'dart:async';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:material_ui/material_ui.dart';

import 'package:app/api/cliente_api.dart';
import 'package:app/auth/sesion.dart';
import 'package:app/main.dart';
import 'package:app/navegacion/rutas.dart';

import 'apoyo_incidencias.dart';

Finder _registrarPara() => find.widgetWithText(DropdownButtonFormField<bool>, 'Registrar para');
Finder _decision() => find.widgetWithText(DropdownButtonFormField<String>, 'Decisión');

void main() {
  testWidgets('rrhh_elige_persona_y_decision', (tester) async {
    final red = RedIncidencias(
      rol: 'rrhh',
      alBuscar: (texto) async => [empleadoJson(7, 'Luis Pérez'), empleadoJson(8, 'Luisa Gómez')],
    );
    await abrirIncidencias(tester, red);
    await elegirFechaDeHoy(tester, 'Fecha de inicio');
    await elegirOpcion(tester, desplegableDeMotivo(), 'Enfermedad');

    // La decisión es obligatoria para RRHH.
    await tocar(tester, botonRegistrar());
    expect(find.text('Elige una decisión'), findsOneWidget);
    expect(red.cuerpos, isEmpty);

    await elegirOpcion(tester, _registrarPara(), 'Otro empleado');
    await elegirOpcion(tester, _decision(), 'Justificada');
    await tocar(tester, botonRegistrar());
    expect(find.text('Elige un empleado'), findsOneWidget);
    expect(red.cuerpos, isEmpty);

    await escribir(tester, 'Buscar empleado', 'Luis');
    expect(red.registro, contains('GET /api/empleados?pagina=1&por_pagina=10&buscar=Luis'));
    await tocar(tester, find.text('Luis Pérez'));
    expect(find.text('Registrando para Luis Pérez'), findsOneWidget);

    await tocar(tester, botonRegistrar());
    expect(red.cuerpos.single, {
      'tipo': 'ausencia',
      'fecha_inicio': '2027-03-10',
      'fecha_fin': '2027-03-10',
      'motivo_id': 1,
      'persona_id': 7,
      'decision': 'justificada',
    });
    expect(find.text('Registro guardado.'), findsOneWidget);
  });

  testWidgets('rrhh_para_mi_envia_la_decision_sin_persona', (tester) async {
    final red = RedIncidencias(rol: 'rrhh');
    await abrirIncidencias(tester, red);
    await elegirFechaDeHoy(tester, 'Fecha de inicio');
    await elegirOpcion(tester, desplegableDeMotivo(), 'Enfermedad');
    await elegirOpcion(tester, _decision(), 'Injustificada');
    await tocar(tester, botonRegistrar());

    expect(red.cuerpos.single['decision'], 'injustificada');
    expect(red.cuerpos.single.containsKey('persona_id'), isFalse);
  });

  testWidgets('la_busqueda_no_pinta_resultados_de_una_consulta_anterior_lenta', (tester) async {
    final lenta = Completer<List<Map<String, Object?>>>();
    final red = RedIncidencias(
      rol: 'rrhh',
      alBuscar: (texto) => texto == 'Lu' ? lenta.future : Future.value([empleadoJson(7, 'Luis Pérez')]),
    );
    await abrirIncidencias(tester, red);
    await elegirOpcion(tester, _registrarPara(), 'Otro empleado');

    final campo = find.widgetWithText(TextFormField, 'Buscar empleado');
    await tester.ensureVisible(campo);
    await tester.enterText(campo, 'Lu');
    await tester.pump();
    await tester.enterText(campo, 'Luis');
    await tester.pumpAndSettle();
    expect(find.text('Luis Pérez'), findsOneWidget);

    // La consulta vieja responde tarde con otra persona: no debe aparecer.
    lenta.complete([empleadoJson(9, 'Lucía Vieja')]);
    await tester.pumpAndSettle();
    expect(find.text('Lucía Vieja'), findsNothing);
    expect(find.text('Luis Pérez'), findsOneWidget);
  });

  testWidgets('supervisor_ve_su_departamento_sin_botones', (tester) async {
    final red = RedIncidencias(
      rol: 'supervisor',
      departamento: [
        incidenciaJson(id: 3, personaId: 7, persona: 'Luis Pérez', registradaPorId: 7, registradaPor: 'Luis Pérez'),
      ],
    );
    await abrirIncidencias(tester, red);

    expect(find.text('De mi departamento'), findsOneWidget);
    expect(find.text('Luis Pérez'), findsWidgets);
    expect(find.byType(OutlinedButton), findsNothing);
    expect(find.text('Justificar'), findsNothing);
    expect(find.text('Registrar para'), findsNothing);
    expect(find.text('Decisión'), findsNothing);
  });

  testWidgets('si_falla_lo_del_departamento_lo_demas_sigue', (tester) async {
    final red = RedIncidencias(
      rol: 'supervisor',
      departamentoFalla: true,
      mias: [incidenciaJson(motivo: 'Gripe')],
    );
    await abrirIncidencias(tester, red);

    expect(find.text('No se pudo cargar lo de tu departamento.'), findsOneWidget);
    expect(find.text('Gripe'), findsOneWidget);
    expect(botonRegistrar(), findsOneWidget);

    red.departamentoFalla = false;
    await tocar(tester, find.widgetWithText(TextButton, 'Reintentar'));
    expect(find.text('No se pudo cargar lo de tu departamento.'), findsNothing);
  });

  testWidgets('gerencia_y_admin_no_entran', (tester) async {
    for (final rol in ['gerencia', 'admin']) {
      final cliente = MockClient((peticion) async {
        if (peticion.url.path == '/api/auth/yo') {
          return http.Response(sesionJson(rol), 200, headers: cabecerasJson);
        }
        return respuestaJson([]);
      });
      await tester.pumpWidget(
        ProviderScope(
          overrides: [clienteApiProvider.overrideWithValue(ClienteApi(cliente: cliente))],
          child: const AplicacionGestio(),
        ),
      );
      await tester.pumpAndSettle();
      final contenedor = ProviderScope.containerOf(tester.element(find.byType(AplicacionGestio)));

      contenedor.read(rutasProvider).go('/incidencias');
      await tester.pumpAndSettle();

      expect(find.text('Hola, Ana'), findsOneWidget, reason: rol);
      expect(find.text('Cómo funciona'), findsNothing, reason: rol);
      await tester.pumpWidget(const SizedBox());
    }
  });
}
