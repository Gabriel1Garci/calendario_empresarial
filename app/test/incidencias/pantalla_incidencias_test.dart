// Pruebas de la pantalla Ausencias y tardanzas para quien registra lo suyo: formulario, historial, errores y envío.

import 'dart:async';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';

import 'apoyo_incidencias.dart';

void main() {
  testWidgets('registra_ausencia_y_aparece_en_el_historial', (tester) async {
    final red = RedIncidencias();
    await abrirIncidencias(tester, red);
    expect(find.text('Aún no hay registros.'), findsOneWidget);

    await elegirFechaDeHoy(tester, 'Fecha de inicio');
    // La fecha final queda igual a la inicial mientras no se cambie.
    expect(textoDelCampo(tester, 'Fecha de inicio'), '10/03/2027');
    expect(textoDelCampo(tester, 'Fecha final'), '10/03/2027');
    await elegirOpcion(tester, desplegableDeMotivo(), 'Enfermedad');
    await tocar(tester, botonRegistrar());

    expect(red.cuerpos.single, {
      'tipo': 'ausencia',
      'fecha_inicio': '2027-03-10',
      'fecha_fin': '2027-03-10',
      'motivo_id': 1,
    });
    expect(red.veces('GET /api/incidencias/mias'), 2);
    expect(find.text('Registro guardado.'), findsOneWidget);
    expect(find.text('Por validar'), findsOneWidget);
    expect(find.text('1 día'), findsOneWidget);
    expect(find.text('Aún no hay registros.'), findsNothing);
    // El formulario queda limpio.
    expect(textoDelCampo(tester, 'Fecha de inicio'), '');
    expect(textoDelCampo(tester, 'Fecha final'), '');
  });

  testWidgets('los_motivos_inactivos_no_se_ofrecen', (tester) async {
    await abrirIncidencias(tester, RedIncidencias());
    await tocar(tester, desplegableDeMotivo());

    expect(find.text('Trámite personal'), findsWidgets);
    expect(find.text('Otro'), findsWidgets);
    expect(find.text('Motivo viejo'), findsNothing);
  });

  testWidgets('tardanza_pide_hora_de_llegada', (tester) async {
    final red = RedIncidencias();
    await abrirIncidencias(tester, red);
    await tocar(tester, find.widgetWithText(SegmentedButton<String>, 'Tardanza'));

    // Una tardanza es de un solo día: no hay fecha final.
    expect(find.widgetWithText(TextFormField, 'Fecha final'), findsNothing);
    await elegirFechaDeHoy(tester, 'Fecha');
    await elegirOpcion(tester, desplegableDeMotivo(), 'Enfermedad');

    await tocar(tester, botonRegistrar());
    expect(find.text('Escribe la hora como HH:MM'), findsOneWidget);
    expect(red.cuerpos, isEmpty);

    // Cualquier minuto es válido (no solo bloques de 30), pero no una hora imposible.
    await escribir(tester, 'Hora de llegada (HH:MM)', '25:10');
    await tocar(tester, botonRegistrar());
    expect(red.cuerpos, isEmpty);

    await escribir(tester, 'Hora de llegada (HH:MM)', '09:17');
    await tocar(tester, botonRegistrar());
    expect(red.cuerpos.single, {
      'tipo': 'tardanza',
      'fecha_inicio': '2027-03-10',
      'hora_llegada': '09:17',
      'motivo_id': 1,
    });
    expect(find.text('1 h 30 min'), findsOneWidget);
  });

  testWidgets('otro_exige_texto', (tester) async {
    final red = RedIncidencias();
    await abrirIncidencias(tester, red);
    await elegirFechaDeHoy(tester, 'Fecha de inicio');

    await tocar(tester, botonRegistrar());
    expect(find.text('Elige un motivo'), findsOneWidget);

    await elegirOpcion(tester, desplegableDeMotivo(), 'Otro');
    await tocar(tester, botonRegistrar());
    expect(find.text('Escribe el motivo'), findsOneWidget);
    expect(red.cuerpos, isEmpty);

    await escribir(tester, 'Describe el motivo', 'Cita en el banco');
    await tocar(tester, botonRegistrar());
    expect(red.cuerpos.single['motivo_otro'], 'Cita en el banco');
    expect(red.cuerpos.single.containsKey('motivo_id'), isFalse);
  });

  testWidgets('el_comentario_solo_se_envia_si_se_escribe', (tester) async {
    final red = RedIncidencias();
    await abrirIncidencias(tester, red);
    await elegirFechaDeHoy(tester, 'Fecha de inicio');
    await elegirOpcion(tester, desplegableDeMotivo(), 'Enfermedad');
    await escribir(tester, 'Comentario (opcional)', '  Con certificado  ');
    await tocar(tester, botonRegistrar());

    expect(red.cuerpos.single['comentario'], 'Con certificado');
  });

  testWidgets('colaborador_no_ve_esos_campos', (tester) async {
    final red = RedIncidencias();
    await abrirIncidencias(tester, red);

    expect(find.text('Registrar para'), findsNothing);
    expect(find.text('Decisión'), findsNothing);
    expect(find.text('De mi departamento'), findsNothing);
    expect(red.registro, isNot(contains('GET /api/incidencias/departamento')));

    await elegirFechaDeHoy(tester, 'Fecha de inicio');
    await elegirOpcion(tester, desplegableDeMotivo(), 'Enfermedad');
    await tocar(tester, botonRegistrar());
    expect(red.cuerpos.single.containsKey('persona_id'), isFalse);
    expect(red.cuerpos.single.containsKey('decision'), isFalse);
  });

  testWidgets('muestra_el_error_de_la_api_sin_perder_lo_escrito', (tester) async {
    final red = RedIncidencias(
      alRegistrar: (_) async =>
          respuestaJson({'error': 'dia_ya_cubierto', 'mensaje': 'Ese día ya está cubierto por tus vacaciones.'}, 409),
    );
    await abrirIncidencias(tester, red);
    await elegirFechaDeHoy(tester, 'Fecha de inicio');
    await elegirOpcion(tester, desplegableDeMotivo(), 'Enfermedad');
    await escribir(tester, 'Comentario (opcional)', 'Fiebre');
    await tocar(tester, botonRegistrar());

    expect(find.text('Ese día ya está cubierto por tus vacaciones.'), findsOneWidget);
    expect(textoDelCampo(tester, 'Fecha de inicio'), '10/03/2027');
    expect(find.text('Fiebre'), findsOneWidget);
    expect(find.text('Enfermedad'), findsWidgets);
    expect(red.veces('GET /api/incidencias/mias'), 1);
    expect(tester.widget<FilledButton>(botonRegistrar()).onPressed, isNotNull);
  });

  testWidgets('no_envia_dos_veces', (tester) async {
    final respuesta = Completer<http.Response>();
    final red = RedIncidencias(alRegistrar: (_) => respuesta.future);
    await abrirIncidencias(tester, red);
    await elegirFechaDeHoy(tester, 'Fecha de inicio');
    await elegirOpcion(tester, desplegableDeMotivo(), 'Enfermedad');

    await tocar(tester, botonRegistrar());
    expect(tester.widget<FilledButton>(botonRegistrar()).onPressed, isNull);
    await tester.tap(botonRegistrar(), warnIfMissed: false);
    await tester.pump();
    expect(red.cuerpos, hasLength(1));

    respuesta.complete(respuestaJson(incidenciaJson(), 201));
    await tester.pumpAndSettle();
    expect(red.cuerpos, hasLength(1));
    expect(tester.widget<FilledButton>(botonRegistrar()).onPressed, isNotNull);
  });

  testWidgets('error_al_cargar_con_reintentar', (tester) async {
    final red = RedIncidencias(fallasDeMias: 1, mias: [incidenciaJson(motivo: 'Gripe')]);
    await abrirIncidencias(tester, red);

    expect(find.text('No se pudo cargar el historial.'), findsOneWidget);
    // El formulario sigue disponible aunque el historial falle.
    expect(botonRegistrar(), findsOneWidget);

    await tocar(tester, find.widgetWithText(TextButton, 'Reintentar'));
    expect(find.text('No se pudo cargar el historial.'), findsNothing);
    expect(find.text('Gripe'), findsOneWidget);
  });

  testWidgets('el_historial_muestra_quien_registro_si_fue_otra_persona_y_los_estados', (tester) async {
    final red = RedIncidencias(
      mias: [
        incidenciaJson(id: 1, estado: 'justificada', registradaPorId: 9, registradaPor: 'Sara Jefa'),
        incidenciaJson(id: 2, estado: 'injustificada', tipo: 'tardanza', horaLlegada: '09:00', minutos: 60),
        incidenciaJson(id: 3, estado: 'registrada'),
      ],
    );
    await abrirIncidencias(tester, red);

    expect(find.text('Justificada'), findsOneWidget);
    expect(find.text('Injustificada'), findsOneWidget);
    expect(find.text('Por validar'), findsOneWidget);
    expect(find.text('Sara Jefa'), findsOneWidget);
    expect(find.text('Ana Prueba'), findsNothing);
    expect(find.text('1 h'), findsOneWidget);
  });

  testWidgets('el_panel_explica_las_reglas_reales', (tester) async {
    await abrirIncidencias(tester, RedIncidencias());

    expect(find.text('Cómo funciona'), findsOneWidget);
    expect(find.textContaining('60 días'), findsOneWidget);
    expect(find.textContaining('31 días'), findsOneWidget);
    expect(find.textContaining('RRHH'), findsWidgets);
  });

  testWidgets('el_campo_de_texto_tiene_su_propio_nodo_de_accesibilidad', (tester) async {
    final semantica = tester.ensureSemantics();
    await abrirIncidencias(tester, RedIncidencias());

    final campo = find.widgetWithText(TextFormField, 'Comentario (opcional)');
    await tester.ensureVisible(campo);
    await tester.pumpAndSettle();
    // Si se fusionara con la tarjeta, el nodo mediría lo que toda la tarjeta.
    expect(tester.getSemantics(campo).rect.size.height, lessThan(tester.getSize(find.byType(Card).first).height));
    semantica.dispose();
  });

  testWidgets('sin_desbordes_a_360_y_1280_px', (tester) async {
    for (final rol in ['colaborador', 'supervisor', 'rrhh']) {
      for (final tamano in const [Size(360, 800), Size(1280, 800)]) {
        final red = RedIncidencias(
          rol: rol,
          mias: [
            incidenciaJson(dias: ['2027-03-01', '2027-03-04'], registradaPorId: 9, registradaPor: 'Sara Jefa'),
            incidenciaJson(
              id: 2,
              tipo: 'tardanza',
              horaLlegada: '09:30',
              minutos: 90,
              motivo: 'Un motivo bastante largo',
            ),
          ],
          departamento: [incidenciaJson(id: 3, personaId: 7, persona: 'Luis Pérez')],
        );
        await abrirIncidencias(tester, red, tamano: tamano);
        await tocar(tester, find.widgetWithText(SegmentedButton<String>, 'Tardanza'));
        if (rol == 'rrhh') {
          await elegirOpcion(
            tester,
            find.widgetWithText(DropdownButtonFormField<bool>, 'Registrar para'),
            'Otro empleado',
          );
        }
        expect(tester.takeException(), isNull, reason: '$rol $tamano');
        await tester.pumpWidget(const SizedBox());
      }
    }
  });
}
