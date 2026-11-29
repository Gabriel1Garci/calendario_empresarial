// Pruebas del guardia de navegación (redirecciones según la sesión) y de la
// validación local del cambio de contraseña.

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';

import 'package:app/api/cliente_api.dart';
import 'package:app/auth/sesion.dart';
import 'package:app/main.dart';
import 'package:app/navegacion/rutas.dart';

String _usuarioJson({required String rol, required bool debeCambiar}) => '''
{"id":1,"nombre":"Ana","apellido":"Pérez","cedula":"8-123-456","correo":"ana@empresa.com",
 "rol":"$rol","departamento_id":null,"fecha_ingreso":null,"salario_mensual":null,
 "debe_cambiar_contrasena":$debeCambiar,"bloqueado":false,"activo":true}''';

Future<void> _abrirAplicacion(WidgetTester tester, MockClient cliente) async {
  await tester.pumpWidget(
    ProviderScope(
      overrides: [
        clienteApiProvider.overrideWithValue(ClienteApi(cliente: cliente)),
      ],
      child: const AplicacionGestio(),
    ),
  );
  await tester.pumpAndSettle();
}

MockClient _clienteConSesion(String rol, {bool debeCambiar = false}) =>
    MockClient((peticion) async => http.Response(
          _usuarioJson(rol: rol, debeCambiar: debeCambiar),
          200,
          headers: {'content-type': 'application/json; charset=utf-8'},
        ));

void main() {
  testWidgets('sin sesión redirige a /login', (tester) async {
    final cliente = MockClient((peticion) async => http.Response(
        '{"error":"no_autenticado","mensaje":"Inicia sesión."}', 401));
    await _abrirAplicacion(tester, cliente);

    expect(find.text('Iniciar sesión'), findsWidgets);
  });

  testWidgets('con debe cambiar redirige a /cambiar-contrasena', (tester) async {
    await _abrirAplicacion(tester, _clienteConSesion('colaborador', debeCambiar: true));

    expect(find.text('Cambia tu contraseña'), findsWidgets);
  });

  testWidgets('colaborador no puede abrir /usuarios', (tester) async {
    await _abrirAplicacion(tester, _clienteConSesion('colaborador'));
    final contexto = tester.element(find.byType(AplicacionGestio));
    final contenedor = ProviderScope.containerOf(contexto);

    contenedor.read(rutasProvider).go('/usuarios');
    await tester.pumpAndSettle();

    expect(find.text('Hola, Ana'), findsOneWidget);
  });

  testWidgets('colaborador_y_admin_no_entran_a_departamentos', (tester) async {
    for (final rol in ['colaborador', 'admin']) {
      await _abrirAplicacion(tester, _clienteConSesion(rol));
      final contenedor = ProviderScope.containerOf(tester.element(find.byType(AplicacionGestio)));

      contenedor.read(rutasProvider).go('/departamentos');
      await tester.pumpAndSettle();

      expect(find.text('Hola, Ana'), findsOneWidget, reason: rol);
      expect(find.text('Nuevo departamento'), findsNothing, reason: rol);
      await tester.pumpWidget(const SizedBox());
    }
  });

  testWidgets('gerencia_no_entra_a_solicitudes_y_colaborador_no_entra_a_aprobaciones', (tester) async {
    for (final (rol, ruta) in [('gerencia', '/solicitudes'), ('colaborador', '/aprobaciones')]) {
      await _abrirAplicacion(tester, _clienteConSesion(rol));
      final contenedor = ProviderScope.containerOf(tester.element(find.byType(AplicacionGestio)));

      contenedor.read(rutasProvider).go(ruta);
      await tester.pumpAndSettle();

      expect(find.text('Hola, Ana'), findsOneWidget, reason: rol);
      expect(find.text('Próximamente'), findsNothing, reason: rol);
      expect(find.text('Nueva solicitud'), findsNothing, reason: rol);
      await tester.pumpWidget(const SizedBox());
    }
  });

  testWidgets('refrescar en /usuarios como admin vuelve a la pantalla de usuarios', (tester) async {
    // Simula abrir el navegador directamente en /usuarios (deep link / refresco).
    tester.platformDispatcher.defaultRouteNameTestValue = '/usuarios';
    addTearDown(tester.platformDispatcher.clearDefaultRouteNameTestValue);
    final cliente = MockClient((peticion) async {
      final cuerpo = peticion.url.path == '/api/usuarios'
          ? '{"usuarios":[],"pagina":1,"por_pagina":20,"total":0,"total_paginas":1}'
          : _usuarioJson(rol: 'admin', debeCambiar: false);
      return http.Response(cuerpo, 200, headers: {'content-type': 'application/json; charset=utf-8'});
    });
    await _abrirAplicacion(tester, cliente);

    expect(find.text('Nuevo usuario'), findsOneWidget);
    expect(find.text('Hola, Ana'), findsNothing);
  });

  testWidgets('cambio con contraseñas distintas no llama a la API', (tester) async {
    var peticionesPost = 0;
    final cliente = MockClient((peticion) async {
      if (peticion.method == 'POST') peticionesPost++;
      return http.Response(
        _usuarioJson(rol: 'colaborador', debeCambiar: true),
        200,
        headers: {'content-type': 'application/json; charset=utf-8'},
      );
    });
    await _abrirAplicacion(tester, cliente);

    await tester.enterText(find.widgetWithText(TextField, 'Contraseña actual'), 'actual-1234');
    await tester.enterText(find.widgetWithText(TextField, 'Nueva contraseña'), 'nueva-clave-1');
    await tester.enterText(find.widgetWithText(TextField, 'Repite la nueva contraseña'), 'otra-clave-22');
    await tester.tap(find.widgetWithText(FilledButton, 'Cambiar contraseña'));
    await tester.pumpAndSettle();

    expect(find.text('Las contraseñas no coinciden.'), findsOneWidget);
    expect(peticionesPost, 0);
  });

  testWidgets('un 401 fuera de login borra la sesión y vuelve al login', (tester) async {
    // Se sustituye solo la red: así se usa el ClienteApi real y su cableado del 401.
    // Mi portal también pide datos al abrir Inicio: la sesión "vence" solo cuando la prueba lo indica.
    var sesionVencida = false;
    final red = MockClient((peticion) async {
      if (peticion.url.path == '/api/auth/yo' || !sesionVencida) {
        return http.Response(
          _usuarioJson(rol: 'colaborador', debeCambiar: false),
          200,
          headers: {'content-type': 'application/json; charset=utf-8'},
        );
      }
      return http.Response('{"error":"no_autenticado","mensaje":"Debe iniciar sesión."}', 401);
    });
    await tester.pumpWidget(
      ProviderScope(
        overrides: [httpClienteProvider.overrideWithValue(red)],
        child: const AplicacionGestio(),
      ),
    );
    await tester.pumpAndSettle();
    expect(find.text('Hola, Ana'), findsOneWidget);

    final contenedor = ProviderScope.containerOf(tester.element(find.byType(AplicacionGestio)));
    sesionVencida = true;
    await expectLater(contenedor.read(clienteApiProvider).get('/usuarios'), throwsA(isA<ErrorApi>()));
    await tester.pumpAndSettle();

    expect(find.text('Iniciar sesión'), findsWidgets);
  });

  testWidgets('rrhh puede abrir /usuarios y la ve de solo lectura', (tester) async {
    tester.platformDispatcher.defaultRouteNameTestValue = '/usuarios';
    addTearDown(tester.platformDispatcher.clearDefaultRouteNameTestValue);
    final cliente = MockClient((peticion) async {
      final cuerpo = peticion.url.path == '/api/usuarios'
          ? '{"usuarios":[],"pagina":1,"por_pagina":20,"total":0,"total_paginas":1}'
          : _usuarioJson(rol: 'rrhh', debeCambiar: false);
      return http.Response(cuerpo, 200, headers: {'content-type': 'application/json; charset=utf-8'});
    });
    await _abrirAplicacion(tester, cliente);

    expect(find.text('Hola, Ana'), findsNothing);
    expect(find.text('Usuarios'), findsWidgets);
    expect(find.text('Nuevo usuario'), findsNothing);
  });

  testWidgets('el cambio obligatorio de contraseña ofrece cerrar sesión', (tester) async {
    final peticiones = <String>[];
    final cliente = MockClient((peticion) async {
      peticiones.add('${peticion.method} ${peticion.url.path}');
      if (peticion.url.path == '/api/auth/logout') return http.Response('', 204);
      return http.Response(
        _usuarioJson(rol: 'colaborador', debeCambiar: true),
        200,
        headers: {'content-type': 'application/json; charset=utf-8'},
      );
    });
    await _abrirAplicacion(tester, cliente);
    expect(find.text('Cambia tu contraseña'), findsWidgets);

    await tester.tap(find.widgetWithText(TextButton, 'Cerrar sesión'));
    await tester.pumpAndSettle();

    expect(peticiones, contains('POST /api/auth/logout'));
    expect(find.text('Iniciar sesión'), findsWidgets);
  });
}
