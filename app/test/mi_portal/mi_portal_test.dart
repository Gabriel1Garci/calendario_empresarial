// Pruebas de Mi portal (la pantalla de Inicio de quien solicita): tarjetas de saldo, notas, errores y roles sin saldo.
// Se simula solo la red con un MockClient; el resto (providers, widgets) es el real.

import 'dart:convert';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

import 'package:app/auth/sesion.dart';
import 'package:app/calendario/fechas_calendario.dart';
import 'package:app/inicio/pantalla_inicio.dart';
import 'package:app/mi_portal/mi_portal.dart' show anchoColumnaSaldo, anchoDosColumnas;

import '../calendario/apoyo_calendario.dart' show eventoJson, respuestaJson;

const _cabeceras = {'content-type': 'application/json; charset=utf-8'};

String _sesion(String rol) => jsonEncode({
  'id': 9,
  'nombre': 'Sara',
  'apellido': 'Jefa',
  'cedula': '8-1-200',
  'correo': 'sara@empresa.com',
  'rol': rol,
  'departamento_id': 1,
  'fecha_ingreso': null,
  'salario_mensual': null,
  'debe_cambiar_contrasena': false,
  'bloqueado': false,
  'activo': true,
});

http.Response _json(Object? cuerpo, [int estado = 200]) =>
    http.Response(jsonEncode(cuerpo), estado, headers: _cabeceras);

Map<String, Object?> _saldo({
  String? fechaIngreso = '2026-01-05',
  String disponibles = '8.64',
  String ajustes = '0',
  List<Map<String, Object?>> historial = const [],
}) => {
  'fecha_ingreso': fechaIngreso,
  'saldo': {
    'acumulados': '30',
    'tomados': '7',
    'en_tramite': '3',
    'ajustes': ajustes,
    'disponibles': disponibles,
    'disponibles_enteros': 8,
  },
  'ajustes': historial,
};

Map<String, Object?> _solicitud(int id) => {
  'id': id,
  'solicitante': {'id': 9, 'nombre_completo': 'Sara Jefa'},
  'departamento': {'id': 1, 'nombre': 'Ventas'},
  'tipo': 'vacaciones',
  'tipo_permiso': null,
  'fecha_inicio': '2027-03-01',
  'fecha_fin': '2027-03-07',
  'hora_inicio': null,
  'hora_fin': null,
  'comentario': null,
  'estado': 'pendiente_supervisor',
  'con_goce': null,
  'motivo_rechazo': null,
  'mensaje_devolucion': null,
  'dias_de_cupo': 5,
  'horas': null,
  'enviada_en': '2027-02-01T13:05:00.123',
};

/// Respuesta del calendario del equipo: vacía si no se indica otra cosa.
http.Response _calendario({Object? cuerpo, int estado = 200}) => _json(cuerpo ?? respuestaJson(), estado);

MockClient _cliente(
  String rol, {
  Object? saldo,
  List<Map<String, Object?>> solicitudes = const [],
  List<String>? registro,
  http.Response Function()? calendario,
}) {
  return MockClient((peticion) async {
    registro?.add('${peticion.method} ${peticion.url.path}');
    switch (peticion.url.path) {
      case '/api/auth/yo':
        return http.Response(_sesion(rol), 200, headers: _cabeceras);
      case '/api/saldo/mio':
        return _json(saldo ?? _saldo());
      case '/api/solicitudes/mias':
        return _json(solicitudes);
      case '/api/calendario':
        return (calendario ?? _calendario)();
    }
    return _json(<String, Object?>{});
  });
}

Future<void> _abrir(WidgetTester tester, MockClient red, {Size tamano = const Size(1000, 900)}) async {
  tester.view.physicalSize = tamano;
  tester.view.devicePixelRatio = 1;
  addTearDown(tester.view.reset);
  await tester.pumpWidget(
    ProviderScope(
      overrides: [httpClienteProvider.overrideWithValue(red)],
      child: const MaterialApp(home: PantallaInicio()),
    ),
  );
  await tester.pumpAndSettle();
}

void main() {
  testWidgets('mi_portal_muestra_los_cuatro_numeros', (tester) async {
    final semantica = tester.ensureSemantics();
    final red = _cliente(
      'colaborador',
      saldo: _saldo(
        ajustes: '12.5',
        historial: [
          {
            'id': 1,
            'dias': '12.5',
            'motivo': 'Saldo inicial',
            'registrado_por': 'Ana Prueba',
            'creado_en': '2027-01-10T15:00:00.000',
          },
        ],
      ),
      solicitudes: [_solicitud(1)],
    );
    await _abrir(tester, red);

    expect(find.text('Hola, Sara'), findsOneWidget);
    expect(find.text('Colaborador'), findsOneWidget);
    for (final etiqueta in ['Disponibles', 'Acumulados', 'Tomados', 'En trámite']) {
      expect(find.text(etiqueta), findsOneWidget);
    }
    expect(find.text('8.64'), findsOneWidget);
    expect(find.bySemanticsLabel('Disponibles: 8.64 días'), findsOneWidget);
    expect(find.bySemanticsLabel('Acumulados: 30 días'), findsOneWidget);
    expect(find.bySemanticsLabel('Tomados: 7 días'), findsOneWidget);
    expect(find.bySemanticsLabel('En trámite: 3 días'), findsOneWidget);
    expect(find.text('Incluye ajustes de RRHH: +12.5 días.'), findsOneWidget);
    // Acciones rápidas, últimas solicitudes e historial de ajustes.
    expect(find.widgetWithText(FilledButton, 'Nueva solicitud'), findsOneWidget);
    expect(find.widgetWithText(OutlinedButton, 'Mis solicitudes'), findsOneWidget);
    expect(find.widgetWithText(OutlinedButton, 'Aprobaciones'), findsNothing);
    expect(find.text('Últimas solicitudes'), findsOneWidget);
    expect(find.textContaining('Vacaciones'), findsWidgets);
    expect(find.text('Ajustes de saldo'), findsOneWidget);
    expect(find.textContaining('Saldo inicial'), findsOneWidget);
    expect(find.textContaining('Ana Prueba'), findsOneWidget);
    semantica.dispose();
  });

  testWidgets('quien_aprueba_ve_el_acceso_a_aprobaciones', (tester) async {
    await _abrir(tester, _cliente('supervisor'));
    expect(find.widgetWithText(OutlinedButton, 'Aprobaciones'), findsOneWidget);
  });

  testWidgets('disponibles_negativo_se_muestra_en_color_de_error', (tester) async {
    await _abrir(tester, _cliente('colaborador', saldo: _saldo(disponibles: '-5')));
    final texto = tester.widget<Text>(find.text('-5'));
    final colorDeError = Theme.of(tester.element(find.text('-5'))).colorScheme.error;
    expect(texto.style?.color, colorDeError);
  });

  testWidgets('mi_portal_avisa_sin_fecha_de_ingreso', (tester) async {
    await _abrir(tester, _cliente('colaborador', saldo: _saldo(fechaIngreso: null, disponibles: '0')));
    expect(
      find.text('Recursos Humanos aún no registra tu fecha de ingreso: todavía no acumulas días.'),
      findsOneWidget,
    );
    // La tarjeta no puede decir lo contrario que el aviso.
    expect(find.text('Acumulas 1 día por cada 11 días.'), findsNothing);
  });

  testWidgets('gerencia_y_admin_no_piden_saldo', (tester) async {
    for (final (rol, nombreDelRol) in [('gerencia', 'Gerencia'), ('admin', 'Administrador')]) {
      final registro = <String>[];
      await _abrir(tester, _cliente(rol, registro: registro));

      expect(find.text('Hola, Sara'), findsOneWidget, reason: rol);
      expect(find.text(nombreDelRol), findsOneWidget, reason: rol);
      expect(find.text('Disponibles'), findsNothing, reason: rol);
      expect(
        registro.where((r) => r.contains('saldo') || r.contains('mias') || r.contains('calendario')),
        isEmpty,
        reason: rol,
      );
      await tester.pumpWidget(const SizedBox());
    }
  });

  testWidgets('error_de_saldo_permite_reintentar', (tester) async {
    var llamadas = 0;
    final red = MockClient((peticion) async {
      switch (peticion.url.path) {
        case '/api/auth/yo':
          return http.Response(_sesion('colaborador'), 200, headers: _cabeceras);
        case '/api/saldo/mio':
          llamadas++;
          return llamadas == 1 ? _json({'error': 'interno', 'mensaje': 'Falló'}, 500) : _json(_saldo());
        case '/api/calendario':
          return _calendario();
      }
      return _json(<Object?>[]);
    });
    await _abrir(tester, red);

    expect(find.text('No se pudo cargar tu saldo.'), findsOneWidget);
    expect(find.text('Hola, Sara'), findsOneWidget);
    await tester.tap(find.widgetWithText(TextButton, 'Reintentar'));
    await tester.pumpAndSettle();

    expect(find.text('No se pudo cargar tu saldo.'), findsNothing);
    expect(find.text('8.64'), findsOneWidget);
  });

  testWidgets('a_400_px_de_ancho_se_desplaza_sin_desbordar', (tester) async {
    await _abrir(
      tester,
      _cliente('supervisor', solicitudes: [_solicitud(1), _solicitud(2)]),
      tamano: const Size(400, 700),
    );

    expect(tester.takeException(), isNull);
    await tester.scrollUntilVisible(find.text('Últimas solicitudes'), 200, scrollable: find.byType(Scrollable).first);
    expect(tester.takeException(), isNull);
  });

  testWidgets('nueva_solicitud_abre_el_formulario_ahi_mismo', (tester) async {
    await _abrir(tester, _cliente('colaborador'));
    await tester.tap(find.widgetWithText(FilledButton, 'Nueva solicitud'));
    await tester.pumpAndSettle();

    expect(find.byType(AlertDialog), findsOneWidget);
    expect(find.text('Tipo de solicitud'), findsOneWidget);
  });

  testWidgets('a_400_800_y_1400_px_no_desborda_y_las_tarjetas_miden_lo_mismo', (tester) async {
    for (final tamano in const [Size(400, 900), Size(800, 900), Size(1400, 900)]) {
      await _abrir(tester, _cliente('supervisor', solicitudes: [_solicitud(1), _solicitud(2)]), tamano: tamano);
      expect(tester.takeException(), isNull, reason: '$tamano');
      expect(find.text('Hola, Sara'), findsOneWidget);
      final alturas = [
        for (final etiqueta in ['Disponibles', 'Acumulados', 'Tomados', 'En trámite'])
          tester.getSize(find.ancestor(of: find.text(etiqueta), matching: find.byType(Card)).first).height,
      ];
      // 4 por fila desde 720 px de contenido (800 de pantalla) y 2 por fila debajo; desde `anchoDosColumnas` de
      // contenido van en columna, de una por fila. En cada fila, la misma altura. El contenido mide el ancho menos 48.
      final dosColumnas = tamano.width >= anchoDosColumnas + 48;
      final porFila = dosColumnas ? 1 : (tamano.width >= 800 ? 4 : 2);
      for (var inicio = 0; inicio < 4; inicio += porFila) {
        expect(alturas.sublist(inicio, inicio + porFila).toSet().length, 1, reason: '$tamano');
      }
      if (dosColumnas) {
        final tarjeta = find.ancestor(of: find.text('Disponibles'), matching: find.byType(Card)).first;
        expect(tester.getSize(tarjeta).width, closeTo(anchoColumnaSaldo, 1));
      }
      await tester.pumpWidget(const SizedBox());
    }
  });

  testWidgets('el umbral de dos columnas no deja la cuadrícula por debajo de su mínimo', (tester) async {
    // El contenido de Inicio mide el ancho de la pantalla menos 48 de margen.
    await _abrir(tester, _cliente('colaborador'), tamano: Size(anchoDosColumnas + 48, 900));
    expect(tester.takeException(), isNull);
    final tarjeta = find.ancestor(of: find.text('Disponibles'), matching: find.byType(Card)).first;
    expect(tester.getSize(tarjeta).width, closeTo(anchoColumnaSaldo, 1));
    await tester.pumpWidget(const SizedBox());

    await _abrir(tester, _cliente('colaborador'), tamano: Size(anchoDosColumnas + 47, 900));
    expect(tester.takeException(), isNull);
    // Apilado: las tarjetas van cuatro por fila, no en la columna estrecha.
    expect(tester.getSize(tarjeta).width, lessThan(anchoColumnaSaldo));
    expect(tester.getTopLeft(find.text('Acumulados')).dy, tester.getTopLeft(find.text('Disponibles')).dy);
  });

  testWidgets('la tarjeta destacada dibuja la barra y la nota; sin base no hay barra', (tester) async {
    await _abrir(tester, _cliente('colaborador'));
    expect(find.byType(LinearProgressIndicator), findsOneWidget);
    expect(find.text('Acumulas 1 día por cada 11 días.'), findsOneWidget);
    await tester.pumpWidget(const SizedBox());

    final sinBase = _saldo(disponibles: '0');
    (sinBase['saldo'] as Map<String, Object?>)['acumulados'] = '0';
    await _abrir(tester, _cliente('colaborador', saldo: sinBase));
    expect(find.byType(LinearProgressIndicator), findsNothing);
  });

  testWidgets('en ancho las tarjetas van en columna a la izquierda del calendario', (tester) async {
    final historial = [
      {
        'id': 1,
        'dias': '12.5',
        'motivo': 'Saldo inicial con un motivo bastante largo para comprobar que el texto se ajusta en alto',
        'registrado_por': 'Ana Prueba',
        'creado_en': '2027-01-10T15:00:00.000',
      },
    ];
    await _abrir(
      tester,
      _cliente(
        'colaborador',
        saldo: _saldo(ajustes: '12.5', historial: historial),
      ),
      tamano: const Size(1600, 1000),
    );

    final disponibles = tester.getTopLeft(find.text('Disponibles'));
    final acumulados = tester.getTopLeft(find.text('Acumulados'));
    final tomados = tester.getTopLeft(find.text('Tomados'));
    final enTramite = tester.getTopLeft(find.text('En trámite'));
    expect([acumulados.dx, tomados.dx, enTramite.dx], everyElement(disponibles.dx));
    expect(disponibles.dy < acumulados.dy && acumulados.dy < tomados.dy && tomados.dy < enTramite.dy, isTrue);
    final tarjetaDisponibles = find.ancestor(of: find.text('Disponibles'), matching: find.byType(Card)).first;
    final bordeDerecho = tester.getTopRight(tarjetaDisponibles).dx;
    expect(tester.getTopLeft(find.textContaining('Disponibilidad de equipo')).dx, greaterThan(bordeDerecho));
    // Con ajustes de RRHH en la columna angosta, nada desborda.
    expect(find.text('Ajustes de saldo'), findsOneWidget);
    expect(tester.takeException(), isNull);
  });

  testWidgets('en ancho Últimas solicitudes va debajo del calendario, a la derecha', (tester) async {
    await _abrir(tester, _cliente('colaborador', solicitudes: [_solicitud(1)]), tamano: const Size(1600, 1000));

    // Se comparan los bordes de las tarjetas: cada una deja su propio margen interior al título.
    Offset tarjetaDe(String titulo) =>
        tester.getTopLeft(find.ancestor(of: find.textContaining(titulo), matching: find.byType(Card)).first);
    final calendario = tarjetaDe('Disponibilidad de equipo');
    final ultimas = tarjetaDe('Últimas solicitudes');
    expect(ultimas.dx, calendario.dx);
    expect(ultimas.dy, greaterThan(calendario.dy));
  });

  testWidgets('portal_muestra_el_mes_del_equipo', (tester) async {
    final hoy = DateTime.now();
    final fechaDeHoy = '${hoy.year}-${hoy.month.toString().padLeft(2, '0')}-${hoy.day.toString().padLeft(2, '0')}';
    final red = _cliente(
      'colaborador',
      calendario: () => _calendario(
        cuerpo: respuestaJson(
          eventos: [
            eventoJson(persona: 'Ana Ruiz', fechas: [fechaDeHoy]),
          ],
        ),
      ),
    );
    await _abrir(tester, red);

    expect(find.text('Disponibilidad de equipo — ${tituloDeMes(hoy)}'), findsOneWidget);
    expect(find.text('Ana Ruiz'), findsOneWidget);
    expect(find.text('Ver calendario completo'), findsOneWidget);
    // Va entre el saldo y las últimas solicitudes.
    final arriba = tester.getTopLeft(find.text('Disponibles')).dy;
    final tarjeta = tester.getTopLeft(find.textContaining('Disponibilidad de equipo')).dy;
    final abajo = tester.getTopLeft(find.text('Últimas solicitudes')).dy;
    expect(arriba < tarjeta && tarjeta < abajo, isTrue);
  });

  testWidgets('si_el_calendario_falla_el_resto_del_portal_sigue', (tester) async {
    final red = _cliente(
      'colaborador',
      solicitudes: [_solicitud(1)],
      calendario: () => _calendario(cuerpo: {'error': 'interno', 'mensaje': 'Falló'}, estado: 500),
    );
    await _abrir(tester, red);

    expect(find.text('No se pudo cargar el calendario.'), findsOneWidget);
    expect(find.widgetWithText(TextButton, 'Reintentar'), findsOneWidget);
    // El saldo y las solicitudes siguen a la vista.
    expect(find.text('8.64'), findsOneWidget);
    expect(find.text('Últimas solicitudes'), findsOneWidget);
    expect(find.textContaining('Vacaciones'), findsWidgets);
    expect(find.text('No se pudo cargar tu saldo.'), findsNothing);
  });

  testWidgets('sin_departamento_lo_explica', (tester) async {
    const explicacion = 'Tu usuario no tiene departamento asignado.';
    final red = _cliente(
      'colaborador',
      calendario: () => _calendario(cuerpo: {'error': 'sin_departamento', 'mensaje': explicacion}, estado: 409),
    );
    await _abrir(tester, red);

    expect(find.text(explicacion), findsOneWidget);
    expect(find.text('Reintentar'), findsNothing);
    expect(find.text('8.64'), findsOneWidget);
  });

  testWidgets('enlace_lleva_a_calendario', (tester) async {
    tester.view.physicalSize = const Size(1280, 900);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    final enrutador = GoRouter(
      routes: [
        GoRoute(path: '/', builder: (_, _) => const PantallaInicio()),
        GoRoute(
          path: '/calendario',
          builder: (_, _) => const Scaffold(body: Text('Pantalla del calendario')),
        ),
      ],
    );
    addTearDown(enrutador.dispose);
    await tester.pumpWidget(
      ProviderScope(
        overrides: [httpClienteProvider.overrideWithValue(_cliente('colaborador'))],
        child: MaterialApp.router(routerConfig: enrutador),
      ),
    );
    await tester.pumpAndSettle();

    await tester.tap(find.text('Ver calendario completo'));
    await tester.pumpAndSettle();

    expect(find.text('Pantalla del calendario'), findsOneWidget);
    // Se llega con `go`, como los demás enlaces del portal: el retroceso del navegador sale de aquí.
    expect(enrutador.state.uri.path, '/calendario');
  });
}
