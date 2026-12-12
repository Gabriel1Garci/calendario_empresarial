// Pruebas de las pestañas de Aprobaciones: Vacaciones y permisos, Horas extra y (solo RRHH) Ausencias y tardanzas.
// Solo se simula la red con un MockClient; providers y widgets son los reales.

import 'dart:convert';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:material_ui/material_ui.dart';

import 'package:app/auth/sesion.dart';
import 'package:app/horas_extra/dialogo_desglose.dart';
import 'package:app/solicitudes/pantalla_aprobaciones.dart';

import '../horas_extra/apoyo_horas_extra.dart';
import '../incidencias/apoyo_incidencias.dart';

Map<String, Object?> _solicitud(int id, {int solicitanteId = 1}) => {
  'id': id,
  'solicitante': {'id': solicitanteId, 'nombre_completo': 'Ana Prueba'},
  'departamento': {'id': 1, 'nombre': 'Ventas'},
  'tipo': 'vacaciones',
  'tipo_permiso': null,
  'fecha_inicio': '2027-03-03',
  'fecha_fin': '2027-03-03',
  'hora_inicio': null,
  'hora_fin': null,
  'comentario': null,
  'estado': 'pendiente_supervisor',
  'con_goce': null,
  'motivo_rechazo': null,
  'mensaje_devolucion': null,
  'dias_de_cupo': 1,
  'horas': null,
  'enviada_en': '2027-02-01T13:05:00.123',
  'aviso_saldo': null,
};

/// Red simulada con las tres bandejas, el registro de peticiones y respuestas de escritura configurables.
class RedAprobaciones {
  String rol;
  List<Map<String, Object?>> solicitudes;
  List<Map<String, Object?>> horasExtra;
  List<Map<String, Object?>> incidencias;
  bool fallaHorasExtra;
  http.Response Function(http.Request)? alEscribir;
  final registro = <String>[];
  final cuerpos = <Map<String, dynamic>>[];

  RedAprobaciones({
    this.rol = 'rrhh',
    List<Map<String, Object?>>? solicitudes,
    List<Map<String, Object?>>? horasExtra,
    List<Map<String, Object?>>? incidencias,
    this.fallaHorasExtra = false,
    this.alEscribir,
  }) : solicitudes = solicitudes ?? [_solicitud(1)],
       horasExtra = horasExtra ?? [horasExtraJson(id: 11), horasExtraJson(id: 12)],
       incidencias = incidencias ?? [incidenciaJson(id: 21), incidenciaJson(id: 22), incidenciaJson(id: 23)];

  int veces(String peticion) => registro.where((r) => r == peticion).length;

  MockClient get cliente => MockClient((peticion) async {
    final ruta = peticion.url.path;
    // El nombre de la empresa lo pide la barra; no forma parte de lo que estas pruebas observan.
    if (ruta == '/api/empresa') return respuestaJson({'nombre': 'Gestio Libre S.A.'});
    registro.add('${peticion.method} $ruta');
    switch (ruta) {
      case '/api/auth/yo':
        return http.Response(sesionJson(rol, id: 9), 200, headers: cabecerasJson);
      case '/api/auth/login':
        rol = 'supervisor';
        return http.Response(sesionJson(rol, id: 10), 200, headers: cabecerasJson);
      case '/api/solicitudes/bandeja-supervisor' || '/api/solicitudes/bandeja-rrhh':
        return respuestaJson(solicitudes);
      case '/api/horas-extra/bandeja-supervisor' || '/api/horas-extra/bandeja-rrhh':
        if (fallaHorasExtra) return respuestaJson({'error': 'interno', 'mensaje': 'Falló.'}, 500);
        return respuestaJson(horasExtra);
      case '/api/incidencias/pendientes':
        return respuestaJson(incidencias);
    }
    cuerpos.add(peticion.body.isEmpty ? {} : jsonDecode(peticion.body) as Map<String, dynamic>);
    if (alEscribir != null) return alEscribir!(peticion);
    // La API responde con el registro ya decidido.
    return respuestaJson(ruta.contains('/horas-extra/') ? horasExtraJson() : incidenciaJson());
  });
}

Future<ProviderContainer> _abrir(
  WidgetTester tester,
  RedAprobaciones red, {
  Size tamano = const Size(1280, 800),
}) async {
  tester.view.physicalSize = tamano;
  tester.view.devicePixelRatio = 1;
  addTearDown(tester.view.reset);
  final contenedor = ProviderContainer(overrides: [httpClienteProvider.overrideWithValue(red.cliente)]);
  addTearDown(contenedor.dispose);
  await contenedor.read(sesionProvider.future);
  await tester.pumpWidget(
    UncontrolledProviderScope(
      container: contenedor,
      child: const MaterialApp(home: PantallaAprobaciones()),
    ),
  );
  await tester.pumpAndSettle();
  return contenedor;
}

Future<void> _irA(WidgetTester tester, String pestana) async {
  final tab = find.widgetWithText(Tab, pestana);
  await tester.ensureVisible(tab);
  await tester.pumpAndSettle();
  await tester.tap(tab);
  await tester.pumpAndSettle();
}

Finder _boton(Type tipo, String texto) => find.widgetWithText(tipo, texto);

/// Toca un botón de la tabla: primero lo trae a la vista, como haría la persona al desplazar.
Future<void> _tocar(WidgetTester tester, Finder boton) async {
  await tester.ensureVisible(boton);
  await tester.pumpAndSettle();
  await tester.tap(boton);
  await tester.pumpAndSettle();
}

void main() {
  testWidgets('rrhh_ve_tres_pestanas_y_supervisor_dos', (tester) async {
    await _abrir(tester, RedAprobaciones(rol: 'rrhh'));
    expect(find.byType(Tab), findsNWidgets(3));
    expect(find.textContaining('Ausencias y tardanzas'), findsOneWidget);
    await tester.pumpWidget(const SizedBox());

    final red = RedAprobaciones(rol: 'supervisor');
    await _abrir(tester, red);
    expect(find.byType(Tab), findsNWidgets(2));
    expect(find.textContaining('Ausencias y tardanzas'), findsNothing);
    expect(red.veces('GET /api/incidencias/pendientes'), 0);
  });

  testWidgets('contador_por_pestana_y_cada_lista_se_pide_una_vez', (tester) async {
    final red = RedAprobaciones(rol: 'rrhh');
    await _abrir(tester, red);

    expect(find.text('Vacaciones y permisos (1)'), findsOneWidget);
    expect(find.text('Horas extra (2)'), findsOneWidget);
    expect(find.text('Ausencias y tardanzas (3)'), findsOneWidget);
    await _irA(tester, 'Horas extra (2)');
    await _irA(tester, 'Ausencias y tardanzas (3)');
    for (final peticion in [
      'GET /api/solicitudes/bandeja-rrhh',
      'GET /api/horas-extra/bandeja-rrhh',
      'GET /api/incidencias/pendientes',
    ]) {
      expect(red.veces(peticion), 1, reason: peticion);
    }
  });

  testWidgets('una_bandeja_que_falla_no_tumba_las_otras', (tester) async {
    final red = RedAprobaciones(rol: 'supervisor', fallaHorasExtra: true);
    await _abrir(tester, red);

    // Sin número en la pestaña que falló; las demás conservan el suyo.
    expect(find.text('Horas extra'), findsOneWidget);
    expect(find.text('Vacaciones y permisos (1)'), findsOneWidget);
    expect(find.text('Ana Prueba'), findsOneWidget);

    await _irA(tester, 'Horas extra');
    expect(find.text('No se pudo cargar la bandeja.'), findsOneWidget);
    red.fallaHorasExtra = false;
    await tester.tap(_boton(TextButton, 'Reintentar'));
    await tester.pumpAndSettle();
    expect(find.text('Horas extra (2)'), findsOneWidget);
    expect(find.text('No se pudo cargar la bandeja.'), findsNothing);
  });

  testWidgets('supervisor_aprueba_horas_extra_y_recarga_la_bandeja', (tester) async {
    final red = RedAprobaciones(rol: 'supervisor');
    await _abrir(tester, red);
    await _irA(tester, 'Horas extra (2)');
    red.registro.clear();

    expect(_boton(OutlinedButton, 'Confirmar'), findsNothing);
    await _tocar(tester, _boton(OutlinedButton, 'Aprobar').first);
    expect(red.registro, isEmpty, reason: 'pide confirmación antes de enviar');
    await tester.tap(_boton(FilledButton, 'Aprobar'));
    await tester.pumpAndSettle();

    expect(red.registro, ['POST /api/horas-extra/11/aprobar-supervisor', 'GET /api/horas-extra/bandeja-supervisor']);
    expect(find.byType(AlertDialog), findsNothing);
  });

  testWidgets('confirmar_horas_extra_recarga_la_bandeja', (tester) async {
    final red = RedAprobaciones(rol: 'rrhh');
    await _abrir(tester, red);
    await _irA(tester, 'Horas extra (2)');
    red.registro.clear();

    await _tocar(tester, _boton(OutlinedButton, 'Confirmar').first);
    expect(find.textContaining('desglose queda fijo'), findsOneWidget);
    await tester.tap(_boton(FilledButton, 'Confirmar'));
    await tester.pumpAndSettle();

    expect(red.registro, ['POST /api/horas-extra/11/confirmar', 'GET /api/horas-extra/bandeja-rrhh']);
  });

  testWidgets('rechazar_exige_motivo', (tester) async {
    final red = RedAprobaciones(rol: 'supervisor');
    await _abrir(tester, red);
    await _irA(tester, 'Horas extra (2)');
    red.registro.clear();

    await _tocar(tester, _boton(OutlinedButton, 'Rechazar').first);
    await tester.tap(_boton(FilledButton, 'Rechazar'));
    await tester.pumpAndSettle();
    expect(find.text('Escribe el motivo del rechazo.'), findsOneWidget);
    expect(red.registro, isEmpty);

    await tester.enterText(find.byType(TextFormField), 'Sin autorización');
    await tester.tap(_boton(FilledButton, 'Rechazar'));
    await tester.pumpAndSettle();

    expect(red.registro, ['POST /api/horas-extra/11/rechazar', 'GET /api/horas-extra/bandeja-supervisor']);
    expect(red.cuerpos.single, {'motivo': 'Sin autorización'});
  });

  testWidgets('advertencia_de_tope_visible', (tester) async {
    const aviso = 'Con este registro la semana pasa de 9 horas.';
    final red = RedAprobaciones(
      rol: 'rrhh',
      horasExtra: [
        horasExtraJson(id: 11, desglose: desgloseJson(advertencias: [aviso])),
        horasExtraJson(id: 12),
      ],
    );
    await _abrir(tester, red);
    await _irA(tester, 'Horas extra (2)');

    expect(find.text('Supera el tope'), findsOneWidget);
    expect(find.byTooltip(aviso), findsOneWidget);
    expect(_boton(TextButton, 'Ver desglose'), findsNWidgets(2));
    await _tocar(tester, _boton(TextButton, 'Ver desglose').first);
    expect(find.byType(DialogoDesglose), findsOneWidget);
  });

  testWidgets('rrhh_justifica_ausencia', (tester) async {
    final red = RedAprobaciones(rol: 'rrhh');
    await _abrir(tester, red);
    await _irA(tester, 'Ausencias y tardanzas (3)');
    red.registro.clear();

    await _tocar(tester, _boton(OutlinedButton, 'Justificada').first);
    expect(find.textContaining('no se descuenta'), findsOneWidget);
    await tester.tap(_boton(FilledButton, 'Justificada'));
    await tester.pumpAndSettle();

    expect(red.registro, ['POST /api/incidencias/21/decidir', 'GET /api/incidencias/pendientes']);
    expect(red.cuerpos.single, {'decision': 'justificada'});
  });

  testWidgets('injustificada_avisa_que_se_descuenta_en_la_planilla', (tester) async {
    final red = RedAprobaciones(rol: 'rrhh');
    await _abrir(tester, red);
    await _irA(tester, 'Ausencias y tardanzas (3)');

    await _tocar(tester, _boton(OutlinedButton, 'Injustificada').first);
    expect(find.textContaining('se descuenta en la planilla'), findsOneWidget);
    await tester.tap(_boton(FilledButton, 'Injustificada'));
    await tester.pumpAndSettle();

    expect(red.cuerpos.single, {'decision': 'injustificada'});
  });

  testWidgets('error_de_la_api_muestra_el_mensaje_y_recarga_esa_bandeja', (tester) async {
    const mensaje = 'Otra persona ya decidió este registro.';
    final red = RedAprobaciones(
      rol: 'rrhh',
      alEscribir: (_) => respuestaJson({'error': 'estado_invalido', 'mensaje': mensaje}, 409),
    );
    await _abrir(tester, red);
    await _irA(tester, 'Ausencias y tardanzas (3)');
    red.registro.clear();

    await _tocar(tester, _boton(OutlinedButton, 'Justificada').first);
    await tester.tap(_boton(FilledButton, 'Justificada'));
    await tester.pumpAndSettle();
    expect(find.text(mensaje), findsOneWidget);
    expect(red.registro, ['POST /api/incidencias/21/decidir']);

    await tester.tap(_boton(TextButton, 'Cerrar'));
    await tester.pumpAndSettle();
    expect(red.registro, ['POST /api/incidencias/21/decidir', 'GET /api/incidencias/pendientes']);
  });

  testWidgets('si_cambia_la_sesion_se_rehacen_las_pestanas_sin_errores', (tester) async {
    final red = RedAprobaciones(rol: 'rrhh');
    final contenedor = await _abrir(tester, red);
    await _irA(tester, 'Ausencias y tardanzas (3)');

    await contenedor.read(sesionProvider.notifier).iniciar('sara@empresa.com', 'x');
    await tester.pumpAndSettle();

    expect(tester.takeException(), isNull);
    expect(find.byType(Tab), findsNWidgets(2));
    expect(find.textContaining('Ausencias y tardanzas'), findsNothing);
    expect(find.text('Vacaciones y permisos (1)'), findsOneWidget);
  });

  for (final ancho in [360.0, 1280.0]) {
    testWidgets('sin_desbordes_ni_perder_el_desplazamiento_a_${ancho.toInt()}_px', (tester) async {
      final red = RedAprobaciones(
        rol: 'rrhh',
        horasExtra: [
          for (var i = 0; i < 12; i++)
            horasExtraJson(
              id: i + 1,
              desglose: desgloseJson(advertencias: ['Supera el tope semanal de 9 horas.']),
            ),
        ],
        incidencias: [for (var i = 0; i < 12; i++) incidenciaJson(id: i + 1, comentario: 'Comentario ' * 40)],
      );
      await _abrir(tester, red, tamano: Size(ancho, 700));
      for (final pestana in ['Horas extra (12)', 'Ausencias y tardanzas (12)', 'Vacaciones y permisos (1)']) {
        await _irA(tester, pestana);
        expect(tester.takeException(), isNull, reason: pestana);
      }
      await _irA(tester, 'Horas extra (12)');
      expect(find.byType(SingleChildScrollView), findsAtLeastNWidgets(2));
      // El desplazamiento vertical sigue funcionando dentro de la pestaña.
      final vertical = find
          .ancestor(of: find.text('Horas extra por confirmar'), matching: find.byType(SingleChildScrollView))
          .first;
      await tester.drag(vertical, const Offset(0, -300));
      await tester.pumpAndSettle();
      expect(
        tester
            .state<ScrollableState>(find.descendant(of: vertical, matching: find.byType(Scrollable)).first)
            .position
            .pixels,
        greaterThan(0),
      );
      expect(tester.takeException(), isNull);
    });
  }

  group('lo_propio_no_se_decide', () {
    const aviso = 'Es tuyo: lo decide otra persona de RRHH';

    testWidgets('ausencias_y_tardanzas', (tester) async {
      final red = RedAprobaciones(
        rol: 'rrhh',
        incidencias: [incidenciaJson(id: 21, personaId: 9), incidenciaJson(id: 22), incidenciaJson(id: 23)],
      );
      await _abrir(tester, red);
      await _irA(tester, 'Ausencias y tardanzas (3)');

      expect(find.text(aviso), findsOneWidget);
      expect(_boton(OutlinedButton, 'Justificada'), findsNWidgets(2));
      expect(_boton(OutlinedButton, 'Injustificada'), findsNWidgets(2));
    });

    testWidgets('horas_extra', (tester) async {
      final red = RedAprobaciones(
        rol: 'rrhh',
        horasExtra: [horasExtraJson(id: 11, personaId: 9), horasExtraJson(id: 12)],
      );
      await _abrir(tester, red);
      await _irA(tester, 'Horas extra (2)');

      expect(find.text(aviso), findsOneWidget);
      expect(_boton(OutlinedButton, 'Confirmar'), findsOneWidget);
      expect(_boton(OutlinedButton, 'Rechazar'), findsOneWidget);
    });

    testWidgets('vacaciones_y_permisos', (tester) async {
      final red = RedAprobaciones(rol: 'rrhh', solicitudes: [_solicitud(1, solicitanteId: 9), _solicitud(2)]);
      await _abrir(tester, red);

      expect(find.text(aviso), findsOneWidget);
      expect(_boton(OutlinedButton, 'Aprobar'), findsOneWidget);
      expect(_boton(OutlinedButton, 'Rechazar'), findsOneWidget);
    });
  });
}
