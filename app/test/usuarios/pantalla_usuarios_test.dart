// Pruebas de la barra superior por rol y de la pantalla de usuarios (administrador).
// Se simula solo la red con un MockClient; el resto (providers, rutas, widgets) es el real.

import 'dart:convert';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:material_ui/material_ui.dart';

import 'package:app/auth/sesion.dart';
import 'package:app/main.dart';

const _cabeceras = {'content-type': 'application/json; charset=utf-8'};

Map<String, dynamic> _usuario(int id, String nombre,
        {String rol = 'colaborador', bool bloqueado = false, bool activo = true}) =>
    {
      'id': id,
      'nombre': nombre,
      'apellido': 'Prueba',
      'cedula': '8-$id-100',
      'correo': '${nombre.toLowerCase()}@empresa.com',
      'rol': rol,
      'departamento_id': null,
      'fecha_ingreso': '2024-03-01',
      'salario_mensual': '1500.00',
      'debe_cambiar_contrasena': false,
      'bloqueado': bloqueado,
      'activo': activo,
    };

/// Cliente simulado: responde `/auth/yo` con la sesión indicada y delega el resto en `alResponder`.
/// Cada petición queda anotada en `registro` como "METODO /ruta".
MockClient _cliente(String rol, List<String> registro,
    {http.Response Function(http.Request peticion)? alResponder}) {
  return MockClient((peticion) async {
    registro.add('${peticion.method} ${peticion.url.path}');
    if (peticion.url.path == '/api/auth/yo') {
      return http.Response(jsonEncode(_usuario(1, 'Ana', rol: rol)), 200, headers: _cabeceras);
    }
    return alResponder?.call(peticion) ?? http.Response('[]', 200, headers: _cabeceras);
  });
}

Future<void> _abrir(WidgetTester tester, MockClient red) async {
  // Ventana de escritorio: la barra superior muestra el menú completo.
  tester.view.physicalSize = const Size(1280, 800);
  tester.view.devicePixelRatio = 1;
  addTearDown(tester.view.reset);
  await tester.pumpWidget(
    ProviderScope(
      overrides: [httpClienteProvider.overrideWithValue(red)],
      child: const AplicacionGestio(),
    ),
  );
  await tester.pumpAndSettle();
}

void main() {
  testWidgets('admin ve la tabla de usuarios con su estado', (tester) async {
    final registro = <String>[];
    final red = _cliente('admin', registro, alResponder: (_) {
      return http.Response(
        jsonEncode([_usuario(2, 'Luis', bloqueado: true), _usuario(3, 'Marta', activo: false)]),
        200,
        headers: _cabeceras,
      );
    });
    await _abrir(tester, red);

    await tester.tap(find.widgetWithText(TextButton, 'Usuarios'));
    await tester.pumpAndSettle();

    expect(find.text('Luis Prueba'), findsOneWidget);
    expect(find.text('Bloqueado'), findsOneWidget);
    expect(find.text('Inactivo'), findsOneWidget);
    expect(find.text('Desbloquear'), findsOneWidget);
    expect(find.text('Activar'), findsOneWidget);
    expect(find.text('Nuevo usuario'), findsOneWidget);
  });

  testWidgets('colaborador no ve "Usuarios" en el menú', (tester) async {
    await _abrir(tester, _cliente('colaborador', []));

    expect(find.text('Inicio'), findsOneWidget);
    expect(find.text('Usuarios'), findsNothing);
    expect(find.text('Cerrar sesión'), findsOneWidget);
  });

  testWidgets('crear usuario con correo repetido muestra el mensaje 409', (tester) async {
    final registro = <String>[];
    final red = _cliente('admin', registro, alResponder: (peticion) {
      if (peticion.method == 'POST') {
        return http.Response(
          '{"error":"correo_duplicado","mensaje":"Ya existe un usuario con ese correo."}',
          409,
          headers: _cabeceras,
        );
      }
      return http.Response('[]', 200, headers: _cabeceras);
    });
    await _abrir(tester, red);
    await tester.tap(find.widgetWithText(TextButton, 'Usuarios'));
    await tester.pumpAndSettle();

    await tester.tap(find.text('Nuevo usuario'));
    await tester.pumpAndSettle();
    await tester.enterText(find.widgetWithText(TextFormField, 'Nombre'), 'Pedro');
    await tester.enterText(find.widgetWithText(TextFormField, 'Apellido'), 'Gómez');
    await tester.enterText(find.widgetWithText(TextFormField, 'Cédula'), '8-777-100');
    await tester.enterText(find.widgetWithText(TextFormField, 'Correo'), 'repetido@empresa.com');
    await tester.enterText(find.widgetWithText(TextFormField, 'Contraseña inicial'), 'clave-larga-123');
    await tester.tap(find.byType(DropdownButtonFormField<String>));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Colaborador').last);
    await tester.pumpAndSettle();
    await tester.tap(find.widgetWithText(FilledButton, 'Guardar'));
    await tester.pumpAndSettle();

    expect(registro, contains('POST /api/usuarios'));
    expect(find.text('Ya existe un usuario con ese correo.'), findsOneWidget);
    expect(find.byType(AlertDialog), findsOneWidget);
  });

  testWidgets('desbloquear llama a la API y refresca la tabla', (tester) async {
    final registro = <String>[];
    final red = _cliente('admin', registro, alResponder: (peticion) {
      if (peticion.method == 'POST') {
        return http.Response(jsonEncode(_usuario(2, 'Luis')), 200, headers: _cabeceras);
      }
      return http.Response(jsonEncode([_usuario(2, 'Luis', bloqueado: true)]), 200, headers: _cabeceras);
    });
    await _abrir(tester, red);
    await tester.tap(find.widgetWithText(TextButton, 'Usuarios'));
    await tester.pumpAndSettle();
    registro.clear();

    // La tabla es ancha y se desplaza en horizontal: se lleva el botón a la vista antes de pulsarlo.
    await tester.ensureVisible(find.text('Desbloquear'));
    await tester.tap(find.text('Desbloquear'));
    await tester.pumpAndSettle();

    expect(registro, ['POST /api/usuarios/2/desbloquear', 'GET /api/usuarios']);
  });

  /// Abre la pantalla de usuarios con un solo usuario y su formulario de edición.
  Future<List<http.Request>> abrirEdicion(WidgetTester tester) async {
    final puts = <http.Request>[];
    final red = _cliente('admin', [], alResponder: (peticion) {
      if (peticion.method == 'PUT') {
        puts.add(peticion);
        return http.Response(jsonEncode(_usuario(2, 'Luis')), 200, headers: _cabeceras);
      }
      return http.Response(jsonEncode([_usuario(2, 'Luis')]), 200, headers: _cabeceras);
    });
    await _abrir(tester, red);
    await tester.tap(find.widgetWithText(TextButton, 'Usuarios'));
    await tester.pumpAndSettle();
    await tester.ensureVisible(find.text('Editar'));
    await tester.tap(find.text('Editar'));
    await tester.pumpAndSettle();
    return puts;
  }

  testWidgets('editar solo el apellido envía únicamente el apellido', (tester) async {
    final puts = await abrirEdicion(tester);

    await tester.enterText(find.widgetWithText(TextFormField, 'Apellido'), 'Nuevo');
    await tester.tap(find.widgetWithText(FilledButton, 'Guardar'));
    await tester.pumpAndSettle();

    expect(puts, hasLength(1));
    expect(jsonDecode(puts.single.body), {'apellido': 'Nuevo'});
  });

  testWidgets('vaciar un salario guardado muestra error y no envía nada', (tester) async {
    final puts = await abrirEdicion(tester);

    await tester.enterText(find.widgetWithText(TextFormField, 'Salario mensual'), '');
    await tester.tap(find.widgetWithText(FilledButton, 'Guardar'));
    await tester.pumpAndSettle();

    expect(find.text('Este dato no se puede dejar vacío.'), findsOneWidget);
    expect(puts, isEmpty);
    expect(find.byType(AlertDialog), findsOneWidget);
  });
}
