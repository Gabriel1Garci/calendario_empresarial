// Pruebas de la bandeja de aprobaciones del supervisor y de RRHH.
// Se simula solo la red con un MockClient; el resto (providers, widgets) es el real.

import 'dart:convert';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:material_ui/material_ui.dart';

import 'package:app/auth/sesion.dart';
import 'package:app/solicitudes/pantalla_aprobaciones.dart';

const _cabeceras = {'content-type': 'application/json; charset=utf-8'};

Map<String, Object?> _solicitud(
  int id, {
  String tipo = 'vacaciones',
  bool? conGoce,
  int? orden,
  Map<String, Object?>? aviso,
  Map<String, Object?>? avisoSaldo,
  String enviadaEn = '2027-02-01T13:05:00.123',
}) => {
  'id': id,
  'solicitante': {'id': 1, 'nombre_completo': 'Ana Prueba'},
  'departamento': {'id': 1, 'nombre': 'Ventas'},
  'tipo': tipo,
  'tipo_permiso': null,
  'fecha_inicio': '2027-03-03',
  'fecha_fin': '2027-03-03',
  'hora_inicio': null,
  'hora_fin': null,
  'comentario': null,
  'estado': 'pendiente_supervisor',
  'con_goce': conGoce,
  'motivo_rechazo': null,
  'mensaje_devolucion': null,
  'dias_de_cupo': 1,
  'horas': null,
  'enviada_en': enviadaEn,
  'orden_de_llegada': ?orden,
  'aviso_total': ?aviso,
  'aviso_saldo': avisoSaldo,
};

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

/// Cliente simulado: sesión con el rol dado, la bandeja indicada y las escrituras que resuelva `alEscribir`.
MockClient _cliente(
  String rol,
  List<Map<String, Object?>> bandeja, {
  List<String>? registro,
  List<String>? cuerpos,
  http.Response Function(http.Request)? alEscribir,
}) {
  return MockClient((peticion) async {
    // El nombre de la empresa lo pide la barra; no forma parte de lo que estas pruebas observan.
    if (peticion.url.path == '/api/empresa') return _json({'nombre': 'Gestio Libre S.A.'});
    registro?.add('${peticion.method} ${peticion.url.path}');
    switch (peticion.url.path) {
      case '/api/auth/yo':
        return http.Response(_sesion(rol), 200, headers: _cabeceras);
      case '/api/solicitudes/bandeja-supervisor' || '/api/solicitudes/bandeja-rrhh':
        return _json(bandeja);
      // Las otras pestañas de Aprobaciones piden sus listas al entrar; aquí van vacías.
      case '/api/horas-extra/bandeja-supervisor' || '/api/horas-extra/bandeja-rrhh' || '/api/incidencias/pendientes':
        return _json([]);
    }
    cuerpos?.add(peticion.body);
    return alEscribir?.call(peticion) ?? _json({'ok': true});
  });
}

Future<void> _abrirPantalla(WidgetTester tester, MockClient red) async {
  tester.view.physicalSize = const Size(2000, 900);
  tester.view.devicePixelRatio = 1;
  addTearDown(tester.view.reset);
  await tester.pumpWidget(
    ProviderScope(
      overrides: [httpClienteProvider.overrideWithValue(red)],
      child: const MaterialApp(home: PantallaAprobaciones()),
    ),
  );
  await tester.pumpAndSettle();
}

void main() {
  testWidgets('rrhh_ve_orden_de_llegada_y_total_fuera', (tester) async {
    const aviso = {'fecha': '2027-03-03', 'franja': null, 'personas': 3};
    final red = _cliente('rrhh', [_solicitud(1, orden: 1, aviso: aviso), _solicitud(2, orden: 2, aviso: aviso)]);
    await _abrirPantalla(tester, red);

    expect(find.text('Aprobación final de RRHH'), findsOneWidget);
    expect(find.text('Orden'), findsOneWidget);
    expect(find.text('1'), findsOneWidget);
    expect(find.text('2'), findsOneWidget);
    expect(find.text('3 personas fuera el 03/03/2027'), findsNWidgets(2));
    // 13:05 UTC son las 08:05 en Panamá.
    expect(find.text('01/02/2027 08:05'), findsNWidgets(2));
  });

  testWidgets('supervisor_ve_su_bandeja_sin_orden_ni_total', (tester) async {
    final red = _cliente('supervisor', [_solicitud(1)]);
    await _abrirPantalla(tester, red);

    expect(find.text('Bandeja del supervisor'), findsOneWidget);
    expect(find.text('Orden'), findsNothing);
    expect(find.text('Total fuera'), findsNothing);
  });

  testWidgets('lista_vacia_muestra_el_aviso', (tester) async {
    await _abrirPantalla(tester, _cliente('supervisor', []));
    expect(find.text('No hay solicitudes pendientes.'), findsOneWidget);
  });

  testWidgets('supervisor_aprueba_permiso_sin_goce', (tester) async {
    final registro = <String>[];
    final cuerpos = <String>[];
    final red = _cliente(
      'supervisor',
      [_solicitud(5, tipo: 'permiso_dia', conGoce: true)],
      registro: registro,
      cuerpos: cuerpos,
    );
    await _abrirPantalla(tester, red);
    registro.clear();

    await tester.tap(find.widgetWithText(OutlinedButton, 'Aprobar'));
    await tester.pumpAndSettle();
    expect(find.widgetWithText(SwitchListTile, 'Con goce de sueldo'), findsOneWidget);
    await tester.tap(find.byType(SwitchListTile));
    await tester.pumpAndSettle();
    await tester.tap(find.widgetWithText(FilledButton, 'Aprobar'));
    await tester.pumpAndSettle();

    expect(registro, ['POST /api/solicitudes/5/aprobar-supervisor', 'GET /api/solicitudes/bandeja-supervisor']);
    expect(jsonDecode(cuerpos.single), {'con_goce': false});
    expect(find.byType(AlertDialog), findsNothing);
  });

  testWidgets('vacaciones_no_muestran_interruptor_de_goce', (tester) async {
    final cuerpos = <String>[];
    await _abrirPantalla(tester, _cliente('supervisor', [_solicitud(5)], cuerpos: cuerpos));

    await tester.tap(find.widgetWithText(OutlinedButton, 'Aprobar'));
    await tester.pumpAndSettle();
    expect(find.byType(SwitchListTile), findsNothing);
    await tester.tap(find.widgetWithText(FilledButton, 'Aprobar'));
    await tester.pumpAndSettle();

    expect(jsonDecode(cuerpos.single), <String, dynamic>{});
  });

  testWidgets('rechazar_sin_motivo_no_envia', (tester) async {
    final registro = <String>[];
    final cuerpos = <String>[];
    final red = _cliente('supervisor', [_solicitud(5)], registro: registro, cuerpos: cuerpos);
    await _abrirPantalla(tester, red);
    registro.clear();

    await tester.tap(find.widgetWithText(OutlinedButton, 'Rechazar'));
    await tester.pumpAndSettle();
    await tester.tap(find.widgetWithText(FilledButton, 'Rechazar'));
    await tester.pumpAndSettle();

    expect(find.text('Escribe el motivo del rechazo.'), findsOneWidget);
    expect(registro.where((r) => r.endsWith('/rechazar')), isEmpty);

    await tester.enterText(find.byType(TextFormField), 'Cierre de mes');
    await tester.tap(find.widgetWithText(FilledButton, 'Rechazar'));
    await tester.pumpAndSettle();

    expect(registro, ['POST /api/solicitudes/5/rechazar', 'GET /api/solicitudes/bandeja-supervisor']);
    expect(jsonDecode(cuerpos.single), {'motivo': 'Cierre de mes'});
  });

  testWidgets('cupo_lleno_muestra_el_mensaje_y_recarga_al_cerrar', (tester) async {
    const mensaje = 'No se puede aprobar: el día 03/03/2027 ya alcanzó el límite del departamento.';
    final registro = <String>[];
    final red = _cliente(
      'rrhh',
      [
        _solicitud(5, orden: 1, aviso: {'fecha': '2027-03-03', 'franja': null, 'personas': 1}),
      ],
      registro: registro,
      alEscribir: (_) => _json({'error': 'cupo_lleno', 'mensaje': mensaje}, 409),
    );
    await _abrirPantalla(tester, red);
    registro.clear();

    await tester.tap(find.widgetWithText(OutlinedButton, 'Aprobar'));
    await tester.pumpAndSettle();
    await tester.tap(find.widgetWithText(FilledButton, 'Aprobar'));
    await tester.pumpAndSettle();

    expect(find.text(mensaje), findsOneWidget);
    expect(registro, ['POST /api/solicitudes/5/aprobar-rrhh']);

    await tester.tap(find.widgetWithText(TextButton, 'Cerrar'));
    await tester.pumpAndSettle();

    expect(find.byType(AlertDialog), findsNothing);
    expect(registro, ['POST /api/solicitudes/5/aprobar-rrhh', 'GET /api/solicitudes/bandeja-rrhh']);
  });

  testWidgets('bandeja_muestra_saldo_y_dialogo_advierte', (tester) async {
    const negativo = {'saldo_actual': 8, 'dias_solicitados': 15, 'saldo_resultante': -7, 'negativo': true};
    const suficiente = {'saldo_actual': 20, 'dias_solicitados': 5, 'saldo_resultante': 15, 'negativo': false};
    const textoNegativo = 'Saldo actual: 8. Solicita: 15. Quedaría en −7.';
    final red = _cliente('supervisor', [
      _solicitud(1, avisoSaldo: negativo),
      _solicitud(2, avisoSaldo: suficiente),
      _solicitud(3, tipo: 'permiso_dia', conGoce: true),
    ]);
    await _abrirPantalla(tester, red);

    expect(find.text('Saldo'), findsOneWidget);
    expect(find.text(textoNegativo), findsOneWidget);
    expect(find.text('Saldo actual: 20. Solicita: 5. Quedaría en 15.'), findsOneWidget);

    // Con saldo negativo el diálogo repite la advertencia en un recuadro; con saldo suficiente no.
    await tester.tap(find.widgetWithText(OutlinedButton, 'Aprobar').at(0));
    await tester.pumpAndSettle();
    expect(find.text(textoNegativo), findsNWidgets(2));
    await tester.tap(find.widgetWithText(TextButton, 'Cancelar'));
    await tester.pumpAndSettle();

    await tester.tap(find.widgetWithText(OutlinedButton, 'Aprobar').at(1));
    await tester.pumpAndSettle();
    expect(find.text('Saldo actual: 20. Solicita: 5. Quedaría en 15.'), findsOneWidget);
  });
}
