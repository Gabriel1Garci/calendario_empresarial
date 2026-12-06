// Pruebas del formulario de solicitud: aviso de días llenos antes de enviar y de franjas llenas al elegir horas.

import 'dart:convert';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:material_ui/material_ui.dart';

import 'package:app/auth/sesion.dart';
import 'package:app/solicitudes/formulario_solicitud.dart';

const _cabeceras = {'content-type': 'application/json; charset=utf-8'};

/// `disponibles` es el saldo que devuelve `/api/saldo/mio`; con `estadoSaldo` distinto de 200 esa petición falla.
MockClient _cliente(
  List<String> registro, {
  List<Map<String, String>>? rangosPedidos,
  List<Map<String, dynamic>>? cuerposEnviados,
  List<Map<String, Object?>> dias = const [],
  List<Map<String, Object?>> franjas = const [],
  String disponibles = '30',
  int estadoSaldo = 200,
}) {
  return MockClient((peticion) async {
    registro.add('${peticion.method} ${peticion.url.path}');
    if (peticion.method == 'POST') cuerposEnviados?.add(jsonDecode(peticion.body) as Map<String, dynamic>);
    if (peticion.url.path == '/api/saldo/mio') {
      if (estadoSaldo != 200) {
        return http.Response(jsonEncode({'error': 'interno', 'mensaje': 'Falló'}), estadoSaldo, headers: _cabeceras);
      }
      return http.Response(
        jsonEncode({
          'fecha_ingreso': '2026-01-05',
          'saldo': {
            'acumulados': '30',
            'tomados': '0',
            'en_tramite': '0',
            'ajustes': '0',
            'disponibles': disponibles,
            'disponibles_enteros': 3,
          },
          'ajustes': [],
        }),
        200,
        headers: _cabeceras,
      );
    }
    if (peticion.url.path == '/api/solicitudes/disponibilidad') rangosPedidos?.add(peticion.url.queryParameters);
    if (peticion.url.path == '/api/solicitudes/disponibilidad') {
      return http.Response(
        jsonEncode({
          'departamento_id': 1,
          'limite_por_dia': 1,
          'limite_por_hora': 1,
          'dias': dias,
          'franjas_llenas': franjas,
        }),
        200,
        headers: _cabeceras,
      );
    }
    return http.Response('{}', 201, headers: _cabeceras);
  });
}

Future<void> _abrirFormulario(WidgetTester tester, MockClient red, FormularioSolicitud formulario) async {
  tester.view.physicalSize = const Size(1280, 800);
  tester.view.devicePixelRatio = 1;
  addTearDown(tester.view.reset);
  await tester.pumpWidget(
    ProviderScope(
      overrides: [httpClienteProvider.overrideWithValue(red)],
      child: MaterialApp(
        home: Builder(
          builder: (contexto) => TextButton(
            onPressed: () => showDialog<bool>(context: contexto, builder: (_) => formulario),
            child: const Text('Abrir'),
          ),
        ),
      ),
    ),
  );
  await tester.tap(find.text('Abrir'));
  await tester.pumpAndSettle();
}

void main() {
  testWidgets('pide_la_disponibilidad_en_un_rango_que_la_api_acepta_de_maximo_366_dias', (tester) async {
    final rangos = <Map<String, String>>[];
    await _abrirFormulario(tester, _cliente([], rangosPedidos: rangos), const FormularioSolicitud());

    expect(rangos, hasLength(1));
    final desde = DateTime.parse(rangos.single['desde']!);
    final hasta = DateTime.parse(rangos.single['hasta']!);
    expect(hasta.difference(desde).inDays + 1, lessThanOrEqualTo(366));
  });
  testWidgets('rango_con_un_dia_lleno_muestra_el_aviso_y_no_envia', (tester) async {
    final registro = <String>[];
    final red = _cliente(
      registro,
      dias: [
        {
          'fecha': '2027-03-03',
          'laborable': true,
          'feriado': false,
          'lleno': true,
          'hora_entrada': '08:00',
          'hora_salida': '17:00',
        },
      ],
    );
    await _abrirFormulario(
      tester,
      red,
      FormularioSolicitud(fechaInicial: DateTime(2027, 3, 1), fechaFinal: DateTime(2027, 3, 5)),
    );

    await tester.tap(find.widgetWithText(FilledButton, 'Enviar'));
    await tester.pumpAndSettle();

    expect(find.text('El día 03/03/2027 ya no tiene cupo en tu departamento. Ajusta las fechas.'), findsOneWidget);
    expect(registro.where((r) => r.startsWith('POST')), isEmpty);
  });

  testWidgets('permiso_de_dia_con_un_dia_lleno_en_el_rango_tampoco_envia', (tester) async {
    final registro = <String>[];
    final red = _cliente(
      registro,
      dias: [
        {
          'fecha': '2027-03-03',
          'laborable': true,
          'feriado': false,
          'lleno': true,
          'hora_entrada': '08:00',
          'hora_salida': '17:00',
        },
      ],
    );
    await _abrirFormulario(
      tester,
      red,
      FormularioSolicitud(
        tipoInicial: 'permiso_dia',
        fechaInicial: DateTime(2027, 3, 1),
        fechaFinal: DateTime(2027, 3, 5),
      ),
    );

    await tester.tap(find.widgetWithText(FilledButton, 'Enviar'));
    await tester.pumpAndSettle();

    expect(find.text('El día 03/03/2027 ya no tiene cupo en tu departamento. Ajusta las fechas.'), findsOneWidget);
    expect(registro.where((r) => r.startsWith('POST')), isEmpty);
  });

  testWidgets('permiso_por_horas_avisa_si_una_franja_elegida_esta_llena', (tester) async {
    final red = _cliente(
      [],
      dias: [
        {
          'fecha': '2027-03-02',
          'laborable': true,
          'feriado': false,
          'lleno': false,
          'hora_entrada': '08:00',
          'hora_salida': '17:00',
        },
      ],
      franjas: [
        {'fecha': '2027-03-02', 'inicio': '09:30'},
      ],
    );
    await _abrirFormulario(
      tester,
      red,
      FormularioSolicitud(
        tipoInicial: 'permiso_horas',
        fechaInicial: DateTime(2027, 3, 2),
        horaInicialInicio: '09:00',
        horaInicialFin: '10:00',
      ),
    );

    expect(find.textContaining('09:30'), findsOneWidget);
    expect(find.textContaining('ya no está disponible'), findsOneWidget);
  });

  group('permiso_por_horas_de_varios_dias', () {
    Map<String, Object?> dia(String fecha, {bool laborable = true, bool feriado = false}) => {
      'fecha': fecha,
      'laborable': laborable,
      'feriado': feriado,
      'lleno': false,
      'hora_entrada': '08:00',
      'hora_salida': '17:00',
    };

    testWidgets('permiso_por_horas_muestra_fecha_de_fin_y_la_envia', (tester) async {
      final cuerpos = <Map<String, dynamic>>[];
      final red = _cliente(
        [],
        cuerposEnviados: cuerpos,
        dias: [dia('2027-03-02'), dia('2027-03-03'), dia('2027-03-04')],
      );
      await _abrirFormulario(
        tester,
        red,
        FormularioSolicitud(
          tipoInicial: 'permiso_horas',
          fechaInicial: DateTime(2027, 3, 2),
          fechaFinal: DateTime(2027, 3, 4),
          horaInicialInicio: '09:00',
          horaInicialFin: '10:00',
        ),
      );
      expect(find.text('Fecha de fin'), findsOneWidget);

      await tester.tap(find.widgetWithText(FilledButton, 'Enviar'));
      await tester.pumpAndSettle();

      expect(cuerpos.single['fecha_inicio'], '2027-03-02');
      expect(cuerpos.single['fecha_fin'], '2027-03-04');
    });

    testWidgets('fecha_de_fin_vacia_envia_el_mismo_dia', (tester) async {
      final cuerpos = <Map<String, dynamic>>[];
      final red = _cliente(
        [],
        cuerposEnviados: cuerpos,
        dias: [dia('2027-03-02'), dia('2027-03-03'), dia('2027-03-04')],
      );
      await _abrirFormulario(
        tester,
        red,
        FormularioSolicitud(
          tipoInicial: 'permiso_horas',
          fechaInicial: DateTime(2027, 3, 2),
          horaInicialInicio: '09:00',
          horaInicialFin: '10:00',
        ),
      );

      await tester.tap(find.widgetWithText(FilledButton, 'Enviar'));
      await tester.pumpAndSettle();

      expect(cuerpos.single['fecha_inicio'], '2027-03-02');
      expect(cuerpos.single['fecha_fin'], '2027-03-02');
    });

    testWidgets('un_dia_con_cupo_de_dia_lleno_no_bloquea_un_permiso_por_horas_de_varios_dias', (tester) async {
      final cuerpos = <Map<String, dynamic>>[];
      final red = _cliente(
        [],
        cuerposEnviados: cuerpos,
        dias: [
          dia('2027-03-02'),
          {...dia('2027-03-03'), 'lleno': true},
          dia('2027-03-04'),
        ],
      );
      await _abrirFormulario(
        tester,
        red,
        FormularioSolicitud(
          tipoInicial: 'permiso_horas',
          fechaInicial: DateTime(2027, 3, 2),
          fechaFinal: DateTime(2027, 3, 4),
          horaInicialInicio: '09:00',
          horaInicialFin: '10:00',
        ),
      );

      await tester.tap(find.widgetWithText(FilledButton, 'Enviar'));
      await tester.pumpAndSettle();

      expect(find.textContaining('ya no tiene cupo'), findsNothing);
      expect(cuerpos.single['fecha_fin'], '2027-03-04');
    });

    testWidgets('avisa_si_la_franja_esta_llena_en_cualquier_dia_del_rango', (tester) async {
      final red = _cliente(
        [],
        dias: [dia('2027-03-02'), dia('2027-03-03'), dia('2027-03-04')],
        franjas: [
          {'fecha': '2027-03-04', 'inicio': '09:30'},
        ],
      );
      await _abrirFormulario(
        tester,
        red,
        FormularioSolicitud(
          tipoInicial: 'permiso_horas',
          fechaInicial: DateTime(2027, 3, 2),
          fechaFinal: DateTime(2027, 3, 4),
          horaInicialInicio: '09:00',
          horaInicialFin: '10:00',
        ),
      );

      expect(find.textContaining('La franja de las 09:30 del 04/03/2027 ya no está disponible'), findsOneWidget);
    });

    testWidgets('no_avisa_por_una_franja_llena_en_un_dia_que_no_se_trabaja', (tester) async {
      final red = _cliente(
        [],
        dias: [dia('2027-03-02'), dia('2027-03-03', feriado: true)],
        franjas: [
          {'fecha': '2027-03-03', 'inicio': '09:30'},
        ],
      );
      await _abrirFormulario(
        tester,
        red,
        FormularioSolicitud(
          tipoInicial: 'permiso_horas',
          fechaInicial: DateTime(2027, 3, 2),
          fechaFinal: DateTime(2027, 3, 3),
          horaInicialInicio: '09:00',
          horaInicialFin: '10:00',
        ),
      );

      expect(find.textContaining('ya no está disponible'), findsNothing);
    });
  });

  group('hasta_solo_ofrece_horas_posteriores_a_desde', () {
    final dias = [
      {
        'fecha': '2027-03-02',
        'laborable': true,
        'feriado': false,
        'lleno': false,
        'hora_entrada': '08:00',
        'hora_salida': '17:00',
      },
    ];
    // Los dos desplegables de hora son los únicos `DropdownButtonFormField<String>` con tipo "permiso_horas" elegido.
    final desde = find.byType(DropdownButtonFormField<String>).at(1);
    final hasta = find.byType(DropdownButtonFormField<String>).at(2);

    testWidgets('con_desde_elegido_las_opciones_de_hasta_van_despues_de_esa_hora', (tester) async {
      await _abrirFormulario(
        tester,
        _cliente([], dias: dias),
        FormularioSolicitud(
          tipoInicial: 'permiso_horas',
          fechaInicial: DateTime(2027, 3, 2),
          horaInicialInicio: '09:00',
        ),
      );

      await tester.tap(hasta);
      await tester.pumpAndSettle();

      expect(find.text('09:00'), findsOneWidget, reason: 'solo el valor elegido en "Desde", no una opción de "Hasta"');
      expect(find.text('08:30'), findsNothing);
      expect(find.text('09:30'), findsOneWidget);
      expect(find.text('10:00'), findsOneWidget);
    });

    testWidgets('si_desde_pasa_a_una_hora_igual_o_posterior_a_hasta_se_limpia_hasta', (tester) async {
      await _abrirFormulario(
        tester,
        _cliente([], dias: dias),
        FormularioSolicitud(
          tipoInicial: 'permiso_horas',
          fechaInicial: DateTime(2027, 3, 2),
          horaInicialInicio: '09:00',
          horaInicialFin: '10:00',
        ),
      );
      expect(find.text('10:00'), findsOneWidget);

      await tester.tap(desde);
      await tester.pumpAndSettle();
      await tester.tap(find.text('11:00').last);
      await tester.pumpAndSettle();

      expect(find.text('10:00'), findsNothing, reason: '"Hasta" debía quedar sin elegir');
      expect(find.text('11:00'), findsOneWidget);
    });
  });

  group('saldo_en_el_formulario', () {
    FormularioSolicitud vacaciones() =>
        FormularioSolicitud(fechaInicial: DateTime(2027, 3, 1), fechaFinal: DateTime(2027, 3, 7));
    const advertencia = 'Saldo actual: 3. Solicita: 7. Quedaría en −4.';

    testWidgets('formulario_advierte_saldo_negativo_y_deja_enviar', (tester) async {
      final registro = <String>[];
      await _abrirFormulario(tester, _cliente(registro, disponibles: '3.5'), vacaciones());

      expect(find.text('Días solicitados: 7.'), findsOneWidget);
      expect(find.text(advertencia), findsOneWidget);

      await tester.tap(find.widgetWithText(FilledButton, 'Enviar'));
      await tester.pumpAndSettle();

      expect(registro, contains('POST /api/solicitudes'));
      expect(find.byType(AlertDialog), findsNothing);
    });

    testWidgets('con_saldo_suficiente_cuenta_los_dias_pero_no_advierte', (tester) async {
      await _abrirFormulario(tester, _cliente([], disponibles: '30'), vacaciones());

      expect(find.text('Días solicitados: 7.'), findsOneWidget);
      expect(find.textContaining('Saldo actual'), findsNothing);
    });

    testWidgets('formulario_funciona_si_el_saldo_falla', (tester) async {
      final registro = <String>[];
      await _abrirFormulario(tester, _cliente(registro, estadoSaldo: 500), vacaciones());

      expect(find.textContaining('Saldo actual'), findsNothing);
      final enviar = tester.widget<FilledButton>(find.widgetWithText(FilledButton, 'Enviar'));
      expect(enviar.onPressed, isNotNull);

      await tester.tap(find.widgetWithText(FilledButton, 'Enviar'));
      await tester.pumpAndSettle();

      expect(registro, contains('POST /api/solicitudes'));
    });

    testWidgets('permiso_no_muestra_saldo', (tester) async {
      await _abrirFormulario(
        tester,
        _cliente([], disponibles: '3.5'),
        FormularioSolicitud(
          tipoInicial: 'permiso_dia',
          fechaInicial: DateTime(2027, 3, 1),
          fechaFinal: DateTime(2027, 3, 7),
        ),
      );

      expect(find.textContaining('Días solicitados'), findsNothing);
      expect(find.textContaining('Saldo actual'), findsNothing);
    });
  });

  test('franjas_del_horario_diurno_van_de_30_en_30', () {
    final franjas = franjasDelHorario('08:00', '10:00');
    expect(franjas, ['08:00', '08:30', '09:00', '09:30', '10:00']);
  });

  test('franjas_del_horario_que_cruza_medianoche', () {
    final franjas = franjasDelHorario('22:00', '06:00');
    expect(franjas.length, 17);
    expect(franjas.first, '22:00');
    expect(franjas.sublist(0, 5), ['22:00', '22:30', '23:00', '23:30', '00:00']);
    expect(franjas.last, '06:00');
  });
}
