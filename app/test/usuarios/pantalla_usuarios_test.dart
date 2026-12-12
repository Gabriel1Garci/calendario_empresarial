// Pruebas de la barra superior por rol y de la pantalla de usuarios (administrador y RRHH).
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

  testWidgets('sin usuarios muestra el texto vacío y no la paginación', (tester) async {
    await _abrir(tester, _cliente('admin', []));
    await tester.tap(find.widgetWithText(TextButton, 'Usuarios'));
    await tester.pumpAndSettle();

    expect(find.text('Todavía no hay usuarios.'), findsOneWidget);
    expect(find.textContaining('Mostrando'), findsNothing);
  });

  testWidgets('el botón principal queda debajo del título', (tester) async {
    await _abrir(tester, _cliente('admin', []));
    await tester.tap(find.widgetWithText(TextButton, 'Usuarios'));
    await tester.pumpAndSettle();
    final titulo = find.byWidgetPredicate((w) => w is Text && w.data == 'Usuarios' && w.style != null);

    expect(tester.getTopLeft(find.text('Nuevo usuario')).dy, greaterThan(tester.getBottomLeft(titulo).dy));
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

    testWidgets('admin ve el botón en toda fila menos la de otro admin, junto a sus acciones', (tester) async {
      await _abrir(tester, _cliente('admin', [], alResponder: responderLista));
      await tester.tap(find.widgetWithText(TextButton, 'Usuarios'));
      await tester.pumpAndSettle();

      // Colaborador, supervisor, gerencia y rrhh; la fila del admin no lo lleva.
      expect(find.text('Contraseña temporal'), findsNWidgets(4));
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

  testWidgets('desactivar se muestra en un recuadro y la tarjeta llena el ancho', (tester) async {
    tester.view.physicalSize = const Size(2400, 800);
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
    // Con una ventana ancha la tarjeta llena el ancho disponible (la ventana menos el relleno de 16 a cada lado).
    expect(anchoTarjeta, 2400 - 32);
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

  group('gestión de usuarios por RRHH', () {
    // La sesión es la persona 1. El admin no está: la API no se lo entrega a RRHH.
    final lista = [
      _usuario(2, 'Luis'),
      _usuario(3, 'Sara', rol: 'supervisor'),
      _usuario(4, 'Gina', rol: 'gerencia'),
      _usuario(6, 'Rita', rol: 'rrhh'),
      _usuario(1, 'Ana', rol: 'rrhh'),
    ];

    /// Abre Usuarios con el rol dado; `alEscribir` responde los POST y PUT, que quedan en la lista devuelta.
    Future<List<http.Request>> abrirUsuarios(
      WidgetTester tester,
      String rol, {
      http.Response Function(http.Request)? alEscribir,
    }) async {
      final escrituras = <http.Request>[];
      final red = _cliente(
        rol,
        [],
        alResponder: (peticion) {
          if (peticion.method == 'GET') return http.Response(_pagina(lista), 200, headers: _cabeceras);
          escrituras.add(peticion);
          return alEscribir?.call(peticion) ?? http.Response(jsonEncode(_usuario(2, 'Luis')), 200, headers: _cabeceras);
        },
      );
      await _abrir(tester, red);
      await tester.tap(find.widgetWithText(TextButton, 'Usuarios'));
      await tester.pumpAndSettle();
      return escrituras;
    }

    Finder filaConBoton(String boton, int indice) => find.widgetWithText(OutlinedButton, boton).at(indice);

    Future<void> editarFila(WidgetTester tester, int indice) async {
      await tester.ensureVisible(filaConBoton('Editar', indice));
      await tester.tap(filaConBoton('Editar', indice));
      await tester.pumpAndSettle();
    }

    testWidgets('rrhh_gestiona_a_todos_menos_a_si_mismo', (tester) async {
      await abrirUsuarios(tester, 'rrhh');

      expect(find.text('Nuevo usuario'), findsOneWidget);
      expect(find.text('Ana Prueba'), findsOneWidget);
      // Todas las filas menos la propia.
      expect(find.text('Editar'), findsNWidgets(4));
      expect(find.text('Desactivar'), findsNWidgets(4));
      // Colaborador, supervisor y gerencia; la de otra persona de RRHH la pone solo el Admin.
      expect(find.text('Contraseña temporal'), findsNWidgets(3));
      expect(tester.takeException(), isNull);
    });

    testWidgets('rrhh_ve_tres_roles_al_crear', (tester) async {
      await abrirUsuarios(tester, 'rrhh');
      await tester.tap(find.text('Nuevo usuario'));
      await tester.pumpAndSettle();
      await tester.tap(find.widgetWithText(DropdownButtonFormField<String>, 'Rol'));
      await tester.pumpAndSettle();

      for (final rol in ['Colaborador', 'Supervisor', 'Gerencia']) {
        expect(find.widgetWithText(DropdownMenuItem<String>, rol), findsWidgets, reason: rol);
      }
      for (final rol in ['Recursos Humanos', 'Administrador']) {
        expect(find.widgetWithText(DropdownMenuItem<String>, rol), findsNothing, reason: rol);
      }
    });

    testWidgets('admin_ve_los_cinco_roles_al_crear', (tester) async {
      await abrirUsuarios(tester, 'admin');
      await tester.tap(find.text('Nuevo usuario'));
      await tester.pumpAndSettle();
      await tester.tap(find.widgetWithText(DropdownButtonFormField<String>, 'Rol'));
      await tester.pumpAndSettle();

      for (final rol in ['Colaborador', 'Supervisor', 'Recursos Humanos', 'Gerencia', 'Administrador']) {
        expect(find.widgetWithText(DropdownMenuItem<String>, rol), findsWidgets, reason: rol);
      }
    });

    testWidgets('rrhh_edita_a_otro_rrhh_sin_cambiar_el_rol', (tester) async {
      final escrituras = await abrirUsuarios(tester, 'rrhh');
      await editarFila(tester, 3); // Rita, de RRHH

      expect(find.widgetWithText(DropdownButtonFormField<String>, 'Rol'), findsNothing);
      expect(find.widgetWithText(TextFormField, 'Recursos Humanos'), findsOneWidget);
      await tester.enterText(find.widgetWithText(TextFormField, 'Apellido'), 'Nuevo');
      await tester.tap(find.widgetWithText(FilledButton, 'Guardar'));
      await tester.pumpAndSettle();

      expect(escrituras, hasLength(1));
      expect('${escrituras.single.method} ${escrituras.single.url.path}', 'PUT /api/usuarios/6');
      expect(jsonDecode(escrituras.single.body), {'apellido': 'Nuevo'});
    });

    testWidgets('rrhh_cambia_el_rol_de_un_colaborador', (tester) async {
      final escrituras = await abrirUsuarios(tester, 'rrhh');
      await editarFila(tester, 0); // Luis
      await tester.tap(find.widgetWithText(DropdownButtonFormField<String>, 'Rol'));
      await tester.pumpAndSettle();
      await tester.tap(find.text('Supervisor').last);
      await tester.pumpAndSettle();
      await tester.tap(find.widgetWithText(FilledButton, 'Guardar'));
      await tester.pumpAndSettle();

      expect(jsonDecode(escrituras.single.body), {'rol': 'supervisor'});
    });

    testWidgets('rrhh_ve_el_error_de_la_api_en_el_formulario', (tester) async {
      await abrirUsuarios(
        tester,
        'rrhh',
        alEscribir: (_) => http.Response(
          '{"error":"prohibido","mensaje":"No tiene permiso para hacer esto."}',
          403,
          headers: _cabeceras,
        ),
      );
      await editarFila(tester, 0);
      await tester.enterText(find.widgetWithText(TextFormField, 'Apellido'), 'Nuevo');
      await tester.tap(find.widgetWithText(FilledButton, 'Guardar'));
      await tester.pumpAndSettle();

      expect(
        find.descendant(of: find.byType(AlertDialog), matching: find.text('No tiene permiso para hacer esto.')),
        findsOneWidget,
      );
    });
  });
}
