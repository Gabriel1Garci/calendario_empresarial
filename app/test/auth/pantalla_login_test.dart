// Pruebas de la pantalla de login (widget de presentación + cliente HTTP simulado).
// Se inyecta un MockClient en clienteApiProvider para no tocar la red.

import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';

import 'package:app/api/cliente_api.dart';
import 'package:app/auth/sesion.dart';
import 'package:app/main.dart';

const _errorCredenciales = '{"error":"credenciales_invalidas","mensaje":"Correo o contraseña incorrectos."}';

Future<void> _abrirAplicacion(WidgetTester tester, MockClient cliente) async {
  await tester.pumpWidget(
    ProviderScope(
      overrides: [clienteApiProvider.overrideWithValue(ClienteApi(cliente: cliente))],
      child: const AplicacionGestio(),
    ),
  );
  await tester.pumpAndSettle();
}

Future<void> _escribirYEnviar(WidgetTester tester) async {
  await tester.enterText(find.widgetWithText(TextField, 'Correo'), 'ana@empresa.com');
  await tester.enterText(find.widgetWithText(TextField, 'Contraseña'), 'clave-de-prueba');
  await tester.tap(find.text('Iniciar sesión'));
  await tester.pumpAndSettle();
}

void main() {
  testWidgets('login muestra el nombre de la empresa debajo del logo', (tester) async {
    final cliente = MockClient((peticion) async {
      if (peticion.url.path == '/api/empresa') {
        return http.Response('{"nombre":"Comercial Istmo S.A."}', 200, headers: {'content-type': 'application/json'});
      }
      return http.Response(
        '{"error":"no_autenticado","mensaje":"x"}',
        401,
        headers: {'content-type': 'application/json'},
      );
    });
    await tester.pumpWidget(
      ProviderScope(overrides: [httpClienteProvider.overrideWithValue(cliente)], child: const AplicacionGestio()),
    );
    await tester.pumpAndSettle();

    expect(find.text('Comercial Istmo S.A.'), findsOneWidget);
    expect(tester.widget<MaterialApp>(find.byType(MaterialApp)).title, 'Comercial Istmo S.A.');
  });

  testWidgets('login muestra el mensaje de error de la API', (tester) async {
    final cliente = MockClient(
      (peticion) async =>
          http.Response(_errorCredenciales, 401, headers: {'content-type': 'application/json; charset=utf-8'}),
    );
    await _abrirAplicacion(tester, cliente);

    await _escribirYEnviar(tester);

    expect(find.text('Correo o contraseña incorrectos.'), findsOneWidget);
  });

  testWidgets('login envía X-Gestio y el correo escrito', (tester) async {
    http.Request? peticionDeLogin;
    final cliente = MockClient((peticion) async {
      if (peticion.url.path == '/api/auth/login') peticionDeLogin = peticion;
      return http.Response(_errorCredenciales, 401);
    });
    await _abrirAplicacion(tester, cliente);

    await _escribirYEnviar(tester);

    expect(peticionDeLogin, isNotNull);
    expect(peticionDeLogin!.headers['X-Gestio'], '1');
    expect(jsonDecode(peticionDeLogin!.body)['correo'], 'ana@empresa.com');
  });

  testWidgets('login muestra el logo de Gestio Libre', (tester) async {
    final cliente = MockClient((peticion) async => http.Response(_errorCredenciales, 401));
    await _abrirAplicacion(tester, cliente);

    final logo = find.byWidgetPredicate((widget) => widget is Image && widget.semanticLabel == 'Gestio Libre');
    expect(logo, findsOneWidget);
  });
}
