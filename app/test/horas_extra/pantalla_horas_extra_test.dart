// Pruebas de la pantalla Horas extra: formulario (bloques de 30 min, día siguiente, total), historial y errores.

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../incidencias/apoyo_incidencias.dart';
import 'apoyo_horas_extra.dart';

void main() {
  testWidgets('registra_y_aparece_en_el_historial', (tester) async {
    final red = RedHorasExtra();
    await abrirHorasExtra(tester, red);
    expect(find.text('Aún no hay registros.'), findsOneWidget);

    await llenar(tester, inicio: '17:00', fin: '20:00');
    expect(find.text('Total: 3 h'), findsOneWidget);
    await tocar(tester, botonRegistrarHorasExtra());

    expect(red.cuerpos.single, {'inicio': '2027-03-10T17:00', 'fin': '2027-03-10T20:00'});
    expect(red.veces('GET /api/horas-extra/mias'), 2);
    expect(find.text('Registro guardado.'), findsOneWidget);
    expect(find.text('10/03/2027 17:00 – 20:00'), findsOneWidget);
    expect(find.text('Pendiente de supervisor'), findsOneWidget);
    expect(find.text('Aún no hay registros.'), findsNothing);
    // El formulario queda limpio.
    expect(textoDelCampo(tester, 'Fecha'), '');
    expect(find.text('Total: 3 h'), findsNothing);
  });

  testWidgets('termina_al_dia_siguiente_envia_la_fecha_correcta', (tester) async {
    final red = RedHorasExtra();
    await abrirHorasExtra(tester, red);
    await llenar(tester, inicio: '22:00', fin: '01:00', diaSiguiente: true);
    expect(find.text('Total: 3 h'), findsOneWidget);
    await tocar(tester, botonRegistrarHorasExtra());

    expect(red.cuerpos.single, {'inicio': '2027-03-10T22:00', 'fin': '2027-03-11T01:00'});
    expect(find.text('10/03/2027 22:00 – 11/03/2027 01:00'), findsOneWidget);
  });

  testWidgets('termina_al_dia_siguiente_del_31_de_diciembre_pasa_al_1_de_enero', (tester) async {
    final red = RedHorasExtra();
    await abrirHorasExtra(tester, red, hoy: DateTime(2026, 12, 31));
    await llenar(tester, inicio: '22:30', fin: '00:00', diaSiguiente: true);
    expect(find.text('Total: 1 h 30 min'), findsOneWidget);
    await tocar(tester, botonRegistrarHorasExtra());

    expect(red.cuerpos.single, {'inicio': '2026-12-31T22:30', 'fin': '2027-01-01T00:00'});
  });

  testWidgets('solo_bloques_de_30', (tester) async {
    await abrirHorasExtra(tester, RedHorasExtra());
    for (final buscador in [desplegableInicio(), desplegableFin()]) {
      final desplegable = find.descendant(of: buscador, matching: find.byType(DropdownButton<String>));
      final horas = [for (final item in tester.widget<DropdownButton<String>>(desplegable).items!) item.value!];
      expect(horas.length, 48);
      expect(horas.first, '00:00');
      expect(horas.last, '23:30');
      expect(horas.every((hora) => hora.endsWith(':00') || hora.endsWith(':30')), isTrue);
    }
  });

  testWidgets('sin_la_casilla_el_fin_debe_ser_posterior', (tester) async {
    final red = RedHorasExtra();
    await abrirHorasExtra(tester, red);
    await llenar(tester, inicio: '20:00', fin: '20:00');
    expect(find.textContaining('Total:'), findsNothing);
    await tocar(tester, botonRegistrarHorasExtra());

    expect(find.text('La hora de fin debe ser posterior a la de inicio.'), findsOneWidget);
    expect(red.cuerpos, isEmpty);
  });

  testWidgets('con_la_casilla_no_pasa_de_24_horas', (tester) async {
    final red = RedHorasExtra();
    await abrirHorasExtra(tester, red);
    await llenar(tester, inicio: '09:00', fin: '10:00', diaSiguiente: true);
    expect(find.textContaining('Total:'), findsNothing);
    await tocar(tester, botonRegistrarHorasExtra());

    expect(find.text('El registro no puede pasar de 24 horas.'), findsOneWidget);
    expect(red.cuerpos, isEmpty);
  });

  testWidgets('pide_fecha_y_horas', (tester) async {
    final red = RedHorasExtra();
    await abrirHorasExtra(tester, red);
    await tocar(tester, botonRegistrarHorasExtra());

    expect(find.text('Elige una fecha'), findsOneWidget);
    expect(find.text('Elige la hora de inicio'), findsOneWidget);
    expect(find.text('Elige la hora de fin'), findsOneWidget);
    expect(red.cuerpos, isEmpty);
  });

  testWidgets('el_comentario_solo_se_envia_si_se_escribe', (tester) async {
    final red = RedHorasExtra();
    await abrirHorasExtra(tester, red);
    await llenar(tester, inicio: '17:00', fin: '18:00');
    await escribir(tester, 'Comentario (opcional)', '  Cierre de mes  ');
    await tocar(tester, botonRegistrarHorasExtra());

    expect(red.cuerpos.single['comentario'], 'Cierre de mes');
  });

  testWidgets('error_de_la_api_visible_sin_perder_lo_escrito', (tester) async {
    final red = RedHorasExtra(
      alRegistrar: (_) async =>
          respuestaJson({'error': 'fecha_futura', 'mensaje': 'Solo se registran horas que ya ocurrieron.'}, 400),
    );
    await abrirHorasExtra(tester, red);
    await llenar(tester, inicio: '17:00', fin: '20:00');
    await escribir(tester, 'Comentario (opcional)', 'Cierre');
    await tocar(tester, botonRegistrarHorasExtra());

    expect(find.text('Solo se registran horas que ya ocurrieron.'), findsOneWidget);
    expect(textoDelCampo(tester, 'Fecha'), '10/03/2027');
    expect(find.text('17:00'), findsOneWidget);
    expect(find.text('20:00'), findsOneWidget);
    expect(find.text('Cierre'), findsOneWidget);
    expect(red.veces('GET /api/horas-extra/mias'), 1);
    expect(tester.widget<FilledButton>(botonRegistrarHorasExtra()).onPressed, isNotNull);
  });

  testWidgets('rechazada_muestra_el_motivo_y_no_tiene_desglose', (tester) async {
    final red = RedHorasExtra(
      mias: [horasExtraJson(estado: 'rechazada', motivoRechazo: 'No estaba autorizada')],
    );
    await abrirHorasExtra(tester, red);

    expect(find.text('Rechazada'), findsOneWidget);
    expect(find.text('No estaba autorizada'), findsOneWidget);
    expect(find.text('Ver desglose'), findsNothing);
    // Sin desglose, el total sale del horario.
    expect(find.text('3 h'), findsOneWidget);
  });

  testWidgets('pendiente_sin_desglose_no_ofrece_verlo', (tester) async {
    final red = RedHorasExtra(mias: [horasExtraJson(estado: 'pendiente_rrhh', desglose: null)]);
    await abrirHorasExtra(tester, red);

    expect(find.text('Pendiente de RRHH'), findsOneWidget);
    expect(find.text('Ver desglose'), findsNothing);
  });

  testWidgets('cada_estado_tiene_su_etiqueta', (tester) async {
    final red = RedHorasExtra(
      mias: [
        horasExtraJson(id: 1, estado: 'pendiente_supervisor'),
        horasExtraJson(id: 2, estado: 'pendiente_rrhh'),
        horasExtraJson(id: 3, estado: 'confirmada'),
      ],
    );
    await abrirHorasExtra(tester, red);

    for (final etiqueta in ['Pendiente de supervisor', 'Pendiente de RRHH', 'Confirmada']) {
      expect(find.text(etiqueta), findsOneWidget);
    }
    expect(find.text('Ver desglose'), findsNWidgets(3));
  });

  testWidgets('si_falla_el_historial_el_formulario_sigue_y_se_puede_reintentar', (tester) async {
    final red = RedHorasExtra(mias: [horasExtraJson()], fallasDeMias: 1);
    await abrirHorasExtra(tester, red);

    expect(find.text('No se pudo cargar el historial.'), findsOneWidget);
    expect(botonRegistrarHorasExtra(), findsOneWidget);

    await tocar(tester, find.widgetWithText(TextButton, 'Reintentar'));
    expect(find.text('No se pudo cargar el historial.'), findsNothing);
    expect(find.text('Pendiente de supervisor'), findsOneWidget);
  });

  testWidgets('el_panel_explica_las_reglas_y_cambia_para_el_supervisor', (tester) async {
    await abrirHorasExtra(tester, RedHorasExtra());
    expect(find.text('Cómo funciona'), findsOneWidget);
    expect(find.textContaining('hasta 60 días atrás'), findsOneWidget);
    expect(find.textContaining('bloques de 30 minutos'), findsOneWidget);
    expect(find.textContaining('el supervisor aprueba y RRHH confirma'), findsOneWidget);
    expect(find.textContaining('3 h al día y 9 h por semana'), findsOneWidget);
  });

  testWidgets('supervisor_ve_que_lo_suyo_va_directo_a_rrhh', (tester) async {
    await abrirHorasExtra(tester, RedHorasExtra(rol: 'supervisor'));
    expect(find.textContaining('va directo a RRHH'), findsOneWidget);
    expect(find.textContaining('el supervisor aprueba y RRHH confirma'), findsNothing);
  });

  for (final tamano in [const Size(360, 800), const Size(1280, 800)]) {
    testWidgets('sin_desbordes_a_${tamano.width.toInt()}_px', (tester) async {
      final red = RedHorasExtra(
        mias: [
          horasExtraJson(
            id: 1,
            estado: 'confirmada',
            inicio: '2027-03-07T22:00:00',
            fin: '2027-03-08T01:00:00',
          ),
          horasExtraJson(id: 2, estado: 'rechazada', motivoRechazo: 'Un motivo muy largo ' * 20),
        ],
      );
      await abrirHorasExtra(tester, red, tamano: tamano);
      await llenar(tester, inicio: '17:00', fin: '20:00');
      expect(tester.takeException(), isNull);

      await tocar(tester, find.text('Ver desglose'));
      expect(find.text('Desglose de horas extra'), findsOneWidget);
      expect(tester.takeException(), isNull);
    });
  }
}
