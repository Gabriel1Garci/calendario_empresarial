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
import 'package:app/usuarios/lista_usuarios.dart';

const _cabeceras = {'content-type': 'application/json; charset=utf-8'};

Map<String, dynamic> _usuario(
  int id,
  String nombre, {
  String rol = 'colaborador',
  bool bloqueado = false,
  bool activo = true,
}) => {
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

/// Envuelve una lista de usuarios en el formato paginado de `GET /api/usuarios`.
String _pagina(List<Map<String, dynamic>> usuarios, {int pagina = 1, int porPagina = 20, int? total}) {
  final totalReal = total ?? usuarios.length;
  final totalPaginas = totalReal == 0 ? 1 : ((totalReal + porPagina - 1) ~/ porPagina);
  return jsonEncode({
    'usuarios': usuarios,
    'pagina': pagina,
    'por_pagina': porPagina,
    'total': totalReal,
    'total_paginas': totalPaginas,
  });
}

/// Cliente simulado: responde `/auth/yo` con la sesión indicada y delega el resto en `alResponder`.
/// Cada petición queda anotada en `registro` como "METODO /ruta".
MockClient _cliente(String rol, List<String> registro, {http.Response Function(http.Request peticion)? alResponder}) {
  return MockClient((peticion) async {
    registro.add('${peticion.method} ${peticion.url.path}');
    if (peticion.url.path == '/api/auth/yo') {
      return http.Response(jsonEncode(_usuario(1, 'Ana', rol: rol)), 200, headers: _cabeceras);
    }
    return alResponder?.call(peticion) ?? http.Response(_pagina([]), 200, headers: _cabeceras);
  });
}

Future<void> _abrir(WidgetTester tester, MockClient red) async {
  // Ventana de escritorio: la barra superior muestra el menú completo.
  tester.view.physicalSize = const Size(1280, 800);
  tester.view.devicePixelRatio = 1;
  addTearDown(tester.view.reset);
  await tester.pumpWidget(
    ProviderScope(overrides: [httpClienteProvider.overrideWithValue(red)], child: const AplicacionGestio()),
  );
  await tester.pumpAndSettle();
}

void main() {
  testWidgets('admin ve la tabla de usuarios con su estado', (tester) async {
    final registro = <String>[];
    final red = _cliente(
      'admin',
      registro,
      alResponder: (_) {
        return http.Response(
          _pagina([_usuario(2, 'Luis', bloqueado: true), _usuario(3, 'Marta', activo: false)]),
          200,
          headers: _cabeceras,
        );
      },
    );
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
    final red = _cliente(
      'admin',
      registro,
      alResponder: (peticion) {
        if (peticion.method == 'POST') {
          return http.Response(
            '{"error":"correo_duplicado","mensaje":"Ya existe un usuario con ese correo."}',
            409,
            headers: _cabeceras,
          );
        }
        return http.Response(_pagina([]), 200, headers: _cabeceras);
      },
    );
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
    final red = _cliente(
      'admin',
      registro,
      alResponder: (peticion) {
        if (peticion.method == 'POST') {
          return http.Response(jsonEncode(_usuario(2, 'Luis')), 200, headers: _cabeceras);
        }
        return http.Response(_pagina([_usuario(2, 'Luis', bloqueado: true)]), 200, headers: _cabeceras);
      },
    );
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
    final red = _cliente(
      'admin',
      [],
      alResponder: (peticion) {
        if (peticion.method == 'PUT') {
          puts.add(peticion);
          return http.Response(jsonEncode(_usuario(2, 'Luis')), 200, headers: _cabeceras);
        }
        return http.Response(_pagina([_usuario(2, 'Luis')]), 200, headers: _cabeceras);
      },
    );
    await _abrir(tester, red);
    await tester.tap(find.widgetWithText(TextButton, 'Usuarios'));
    await tester.pumpAndSettle();
    await tester.ensureVisible(find.text('Editar'));
    await tester.tap(find.text('Editar'));
    await tester.pumpAndSettle();
    return puts;
  }

  testWidgets('editar solo el apellido envía solo el apellido', (tester) async {
    final puts = await abrirEdicion(tester);

    await tester.enterText(find.widgetWithText(TextFormField, 'Apellido'), 'Nuevo');
    await tester.tap(find.widgetWithText(FilledButton, 'Guardar'));
    await tester.pumpAndSettle();

    expect(puts, hasLength(1));
    expect(jsonDecode(puts.single.body), {'apellido': 'Nuevo'});
  });

  testWidgets('admin_elige_departamento_al_editar', (tester) async {
    final puts = <http.Request>[];
    final ventas = {
      'id': 5,
      'nombre': 'Ventas',
      'supervisor': null,
      'limite_por_dia': 1,
      'limite_por_hora': 1,
      'horario': {
        'dias_laborables': ['lun', 'mar', 'mie', 'jue', 'vie'],
        'hora_entrada': '08:00',
        'hora_salida': '17:00',
        'almuerzo_minutos': 60,
        'tipo_jornada': 'diurna',
        'horas_efectivas': '8',
        'vigente_desde': '2026-11-27',
      },
      'cantidad_personas': 0,
    };
    final red = _cliente(
      'admin',
      [],
      alResponder: (peticion) {
        if (peticion.method == 'PUT') {
          puts.add(peticion);
          return http.Response(jsonEncode(_usuario(2, 'Luis')), 200, headers: _cabeceras);
        }
        if (peticion.url.path == '/api/departamentos') {
          return http.Response(jsonEncode([ventas]), 200, headers: _cabeceras);
        }
        return http.Response(_pagina([_usuario(2, 'Luis')]), 200, headers: _cabeceras);
      },
    );
    await _abrir(tester, red);
    await tester.tap(find.widgetWithText(TextButton, 'Usuarios'));
    await tester.pumpAndSettle();
    expect(find.text('Departamento'), findsOneWidget); // encabezado de la tabla
    await tester.ensureVisible(find.text('Editar'));
    await tester.tap(find.text('Editar'));
    await tester.pumpAndSettle();

    await tester.tap(find.widgetWithText(DropdownButtonFormField<int?>, 'Departamento'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Ventas').last);
    await tester.pumpAndSettle();
    await tester.tap(find.widgetWithText(FilledButton, 'Guardar'));
    await tester.pumpAndSettle();

    expect(puts, hasLength(1));
    expect(jsonDecode(puts.single.body), {'departamento_id': 5});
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

  group('contraseña temporal', () {
    final lista = [
      _usuario(2, 'Luis', rol: 'colaborador'),
      _usuario(3, 'Sara', rol: 'supervisor'),
      _usuario(4, 'Gina', rol: 'gerencia'),
      _usuario(5, 'Adam', rol: 'admin'),
      _usuario(6, 'Rita', rol: 'rrhh'),
    ];

    http.Response responderLista(http.Request peticion) => http.Response(_pagina(lista), 200, headers: _cabeceras);

    testWidgets('rrhh ve la lista solo de lectura y el botón solo donde puede', (tester) async {
      await _abrir(tester, _cliente('rrhh', [], alResponder: responderLista));
      await tester.tap(find.widgetWithText(TextButton, 'Usuarios'));
      await tester.pumpAndSettle();

      expect(find.text('Luis Prueba'), findsOneWidget);
      // Colaborador, supervisor y gerencia sí; admin y otro rrhh no.
      expect(find.text('Contraseña temporal'), findsNWidgets(3));
      expect(find.text('Nuevo usuario'), findsNothing);
      for (final accion in ['Editar', 'Desactivar', 'Activar', 'Desbloquear']) {
        expect(find.text(accion), findsNothing, reason: accion);
      }
    });

    testWidgets('admin ve el botón solo en la fila de rrhh, junto a sus acciones', (tester) async {
      await _abrir(tester, _cliente('admin', [], alResponder: responderLista));
      await tester.tap(find.widgetWithText(TextButton, 'Usuarios'));
      await tester.pumpAndSettle();

      expect(find.text('Contraseña temporal'), findsOneWidget);
      expect(find.text('Nuevo usuario'), findsOneWidget);
      expect(find.text('Editar'), findsNWidgets(5));
    });

    /// Abre el diálogo de la fila de Luis (colaborador) como rrhh.
    Future<List<http.Request>> abrirDialogo(
      WidgetTester tester, {
      http.Response Function(http.Request)? alAsignar,
    }) async {
      final posts = <http.Request>[];
      final red = _cliente(
        'rrhh',
        [],
        alResponder: (peticion) {
          if (peticion.method == 'POST') {
            posts.add(peticion);
            return alAsignar?.call(peticion) ??
                http.Response(jsonEncode(_usuario(2, 'Luis')), 200, headers: _cabeceras);
          }
          return responderLista(peticion);
        },
      );
      await _abrir(tester, red);
      await tester.tap(find.widgetWithText(TextButton, 'Usuarios'));
      await tester.pumpAndSettle();
      await tester.ensureVisible(find.text('Contraseña temporal').first);
      await tester.tap(find.text('Contraseña temporal').first);
      await tester.pumpAndSettle();
      return posts;
    }

    Future<void> escribirYGuardar(WidgetTester tester, String primera, String segunda) async {
      await tester.enterText(find.widgetWithText(TextFormField, 'Contraseña temporal'), primera);
      await tester.enterText(find.widgetWithText(TextFormField, 'Repite la contraseña'), segunda);
      await tester.tap(find.widgetWithText(FilledButton, 'Guardar'));
      await tester.pumpAndSettle();
    }

    testWidgets('contraseñas distintas no llaman a la API', (tester) async {
      final posts = await abrirDialogo(tester);

      expect(find.text('Mínimo 10 caracteres.'), findsOneWidget);
      await escribirYGuardar(tester, 'temporal-clave-1', 'otra-clave-distinta');

      expect(find.text('Las contraseñas no coinciden.'), findsOneWidget);
      expect(posts, isEmpty);
    });

    testWidgets('éxito: envía la contraseña, cierra y avisa con un SnackBar', (tester) async {
      final posts = await abrirDialogo(tester);

      await escribirYGuardar(tester, 'temporal-clave-1', 'temporal-clave-1');

      expect(posts, hasLength(1));
      expect(posts.single.url.path, '/api/usuarios/2/contrasena-temporal');
      expect(jsonDecode(posts.single.body), {'contrasena_temporal': 'temporal-clave-1'});
      expect(find.byType(AlertDialog), findsNothing);
      expect(find.text('Contraseña temporal asignada. Deberá cambiarla al entrar.'), findsOneWidget);
    });

    testWidgets('el mensaje 400 de la API se muestra dentro del diálogo', (tester) async {
      await abrirDialogo(
        tester,
        alAsignar: (_) {
          return http.Response(
            '{"error":"contrasena_debil","mensaje":"La contraseña debe tener al menos 10 caracteres."}',
            400,
            headers: _cabeceras,
          );
        },
      );

      await escribirYGuardar(tester, 'corta', 'corta');

      expect(find.text('La contraseña debe tener al menos 10 caracteres.'), findsOneWidget);
      expect(find.byType(AlertDialog), findsOneWidget);
    });

    testWidgets('el mensaje 403 de la API se muestra dentro del diálogo', (tester) async {
      await abrirDialogo(
        tester,
        alAsignar: (_) {
          return http.Response(
            '{"error":"prohibido","mensaje":"No tiene permiso para hacer esto."}',
            403,
            headers: _cabeceras,
          );
        },
      );

      await escribirYGuardar(tester, 'temporal-clave-1', 'temporal-clave-1');

      expect(find.text('No tiene permiso para hacer esto.'), findsOneWidget);
      expect(find.byType(AlertDialog), findsOneWidget);
    });

    testWidgets('un fallo de red se muestra dentro del diálogo', (tester) async {
      var cayo = false;
      final red = MockClient((peticion) async {
        if (peticion.url.path == '/api/auth/yo') {
          return http.Response(jsonEncode(_usuario(1, 'Ana', rol: 'rrhh')), 200, headers: _cabeceras);
        }
        if (peticion.method == 'POST') {
          cayo = true;
          throw http.ClientException('sin red');
        }
        return responderLista(peticion);
      });
      await _abrir(tester, red);
      await tester.tap(find.widgetWithText(TextButton, 'Usuarios'));
      await tester.pumpAndSettle();
      await tester.ensureVisible(find.text('Contraseña temporal').first);
      await tester.tap(find.text('Contraseña temporal').first);
      await tester.pumpAndSettle();

      await escribirYGuardar(tester, 'temporal-clave-1', 'temporal-clave-1');

      expect(cayo, isTrue);
      expect(find.text('No se pudo conectar con el servidor. Intenta de nuevo.'), findsOneWidget);
      expect(find.byType(AlertDialog), findsOneWidget);
    });
  });

  testWidgets('crear usuario con la red caída muestra el aviso dentro del diálogo', (tester) async {
    final red = MockClient((peticion) async {
      if (peticion.url.path == '/api/auth/yo') {
        return http.Response(jsonEncode(_usuario(1, 'Ana', rol: 'admin')), 200, headers: _cabeceras);
      }
      if (peticion.method == 'POST') throw http.ClientException('sin red');
      return http.Response(_pagina([]), 200, headers: _cabeceras);
    });
    await _abrir(tester, red);
    await tester.tap(find.widgetWithText(TextButton, 'Usuarios'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Nuevo usuario'));
    await tester.pumpAndSettle();
    await tester.enterText(find.widgetWithText(TextFormField, 'Nombre'), 'Pedro');
    await tester.enterText(find.widgetWithText(TextFormField, 'Apellido'), 'Gómez');
    await tester.enterText(find.widgetWithText(TextFormField, 'Cédula'), '8-777-100');
    await tester.enterText(find.widgetWithText(TextFormField, 'Correo'), 'pedro@empresa.com');
    await tester.enterText(find.widgetWithText(TextFormField, 'Contraseña inicial'), 'clave-larga-123');
    await tester.tap(find.byType(DropdownButtonFormField<String>));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Colaborador').last);
    await tester.pumpAndSettle();
    await tester.tap(find.widgetWithText(FilledButton, 'Guardar'));
    await tester.pumpAndSettle();

    expect(find.text('No se pudo conectar con el servidor. Intenta de nuevo.'), findsOneWidget);
    expect(find.byType(AlertDialog), findsOneWidget);
  });

  testWidgets('una acción de la fila con la red caída muestra un SnackBar', (tester) async {
    final red = MockClient((peticion) async {
      if (peticion.url.path == '/api/auth/yo') {
        return http.Response(jsonEncode(_usuario(1, 'Ana', rol: 'admin')), 200, headers: _cabeceras);
      }
      if (peticion.method == 'POST') throw http.ClientException('sin red');
      return http.Response(_pagina([_usuario(2, 'Luis', bloqueado: true)]), 200, headers: _cabeceras);
    });
    await _abrir(tester, red);
    await tester.tap(find.widgetWithText(TextButton, 'Usuarios'));
    await tester.pumpAndSettle();

    await tester.ensureVisible(find.text('Desbloquear'));
    await tester.tap(find.text('Desbloquear'));
    await tester.pumpAndSettle();

    expect(find.text('No se pudo conectar con el servidor. Intenta de nuevo.'), findsOneWidget);
  });

  testWidgets('cerrar sesión con la red caída avisa y no rompe la barra', (tester) async {
    final red = MockClient((peticion) async {
      if (peticion.url.path == '/api/auth/yo') {
        return http.Response(jsonEncode(_usuario(1, 'Ana')), 200, headers: _cabeceras);
      }
      throw http.ClientException('sin red');
    });
    await _abrir(tester, red);

    await tester.tap(find.text('Cerrar sesión'));
    await tester.pumpAndSettle();

    expect(find.text('No se pudo conectar con el servidor. Intenta de nuevo.'), findsOneWidget);
    expect(find.text('Hola, Ana'), findsOneWidget);
  });

  testWidgets('al cerrar sesión la lista de usuarios no queda guardada', (tester) async {
    final red = _cliente(
      'admin',
      [],
      alResponder: (_) {
        return http.Response(_pagina([_usuario(2, 'Luis')]), 200, headers: _cabeceras);
      },
    );
    await _abrir(tester, red);
    await tester.tap(find.widgetWithText(TextButton, 'Usuarios'));
    await tester.pumpAndSettle();
    final contenedor = ProviderScope.containerOf(tester.element(find.byType(AplicacionGestio)));
    expect(contenedor.read(listaUsuariosProvider.exists), isTrue);

    await tester.tap(find.text('Cerrar sesión'));
    await tester.pumpAndSettle();

    expect(contenedor.read(listaUsuariosProvider.exists), isFalse);
  });

  testWidgets('si el admin se edita a sí mismo se vuelve a pedir /auth/yo', (tester) async {
    final registro = <String>[];
    final red = _cliente(
      'admin',
      registro,
      alResponder: (peticion) {
        if (peticion.method == 'PUT') {
          return http.Response(jsonEncode(_usuario(1, 'Ana')), 200, headers: _cabeceras);
        }
        return http.Response(_pagina([_usuario(1, 'Ana', rol: 'admin')]), 200, headers: _cabeceras);
      },
    );
    await _abrir(tester, red);
    await tester.tap(find.widgetWithText(TextButton, 'Usuarios'));
    await tester.pumpAndSettle();
    registro.clear();

    await tester.ensureVisible(find.text('Editar'));
    await tester.tap(find.text('Editar'));
    await tester.pumpAndSettle();
    await tester.enterText(find.widgetWithText(TextFormField, 'Apellido'), 'Nuevo');
    await tester.tap(find.widgetWithText(FilledButton, 'Guardar'));
    await tester.pumpAndSettle();

    expect(registro, contains('GET /api/auth/yo'));
  });

  testWidgets('desactivar se muestra en un recuadro y la tarjeta se ajusta al ancho de la tabla', (tester) async {
    tester.view.physicalSize = const Size(1600, 800);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);

    final red = _cliente(
      'admin',
      [],
      alResponder: (_) {
        return http.Response(_pagina([_usuario(2, 'Luis')]), 200, headers: _cabeceras);
      },
    );
    await tester.pumpWidget(
      ProviderScope(overrides: [httpClienteProvider.overrideWithValue(red)], child: const AplicacionGestio()),
    );
    await tester.pumpAndSettle();
    await tester.tap(find.widgetWithText(TextButton, 'Usuarios'));
    await tester.pumpAndSettle();

    expect(find.widgetWithText(OutlinedButton, 'Editar'), findsOneWidget);
    expect(find.widgetWithText(OutlinedButton, 'Desactivar'), findsOneWidget);
    final anchoTarjeta = tester.getSize(find.byType(Card)).width;
    expect(anchoTarjeta, lessThan(1500));
  });

  testWidgets('paginación navega entre páginas pidiendo a la API', (tester) async {
    final consultas = <String>[];
    final red = _cliente(
      'admin',
      [],
      alResponder: (peticion) {
        consultas.add(peticion.url.query);
        final pagina = int.parse(peticion.url.queryParameters['pagina'] ?? '1');
        final lista = pagina == 1 ? [_usuario(2, 'Luis')] : [_usuario(3, 'Marta')];
        return http.Response(_pagina(lista, pagina: pagina, porPagina: 20, total: 25), 200, headers: _cabeceras);
      },
    );
    await _abrir(tester, red);
    await tester.tap(find.widgetWithText(TextButton, 'Usuarios'));
    await tester.pumpAndSettle();

    expect(find.text('Luis Prueba'), findsOneWidget);
    expect(find.text('Página 1 de 2'), findsOneWidget);

    await tester.tap(find.widgetWithText(TextButton, 'Siguiente'));
    await tester.pumpAndSettle();

    expect(find.text('Marta Prueba'), findsOneWidget);
    expect(find.text('Página 2 de 2'), findsOneWidget);
    expect(consultas, contains('pagina=2&por_pagina=20'));

    await tester.tap(find.widgetWithText(TextButton, 'Anterior'));
    await tester.pumpAndSettle();

    expect(find.text('Luis Prueba'), findsOneWidget);
    expect(find.text('Página 1 de 2'), findsOneWidget);
  });
}
