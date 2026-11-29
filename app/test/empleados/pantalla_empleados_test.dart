// Pruebas de la pantalla Empleados (RRHH): tabla con saldos, búsqueda, ajuste de saldo y datos laborales.
// Se simula solo la red con un MockClient; el resto (providers, widgets) es el real.

import 'dart:convert';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:material_ui/material_ui.dart';

import 'package:app/auth/sesion.dart';
import 'package:app/empleados/pantalla_empleados.dart';
import 'package:app/main.dart';
import 'package:app/navegacion/rutas.dart';

const _cabeceras = {'content-type': 'application/json; charset=utf-8'};

/// Etiqueta exacta del campo de días: el signo menos es el tipográfico (U+2212).
const _etiquetaDias = 'Días (+ suma, − resta)';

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

Map<String, Object?> _saldo(String disponibles, {String tomados = '0', String enTramite = '0'}) => {
  'acumulados': '30',
  'tomados': tomados,
  'en_tramite': enTramite,
  'ajustes': '0',
  'disponibles': disponibles,
  'disponibles_enteros': 8,
};

Map<String, Object?> _empleado(int id, String nombre, String cedula, String disponibles) => {
  'id': id,
  'nombre_completo': nombre,
  'cedula': cedula,
  'rol': 'colaborador',
  'departamento': {'id': 1, 'nombre': 'Bodega'},
  'fecha_ingreso': '2026-01-05',
  'salario_mensual': '1500.00',
  'saldo': _saldo(disponibles, tomados: '7', enTramite: '3'),
};

Map<String, Object?> _pagina({int pagina = 1, int totalPaginas = 1}) => {
  'empleados': [_empleado(9, 'Sara Jefa', '8-1-200', '30'), _empleado(3, 'Luis Pérez', '8-3-300', '8.64')],
  'pagina': pagina,
  'por_pagina': 20,
  'total': 2,
  'total_paginas': totalPaginas,
};

/// Detalle que devuelve `GET /api/empleados/3` y `POST .../ajustes`: un ajuste previo en el historial.
Map<String, Object?> _detalle() => {
  'fecha_ingreso': '2026-01-05',
  'saldo': _saldo('8.64'),
  'ajustes': [
    {
      'id': 1,
      'dias': '2',
      'motivo': 'Saldo inicial',
      'registrado_por': 'Ana Prueba',
      'creado_en': '2027-01-10T15:00:00.000',
    },
  ],
};

/// Cliente simulado: sesión del rol dado, lista de empleados y `alEscribir` para ajustes y datos laborales.
MockClient _cliente({
  String rol = 'rrhh',
  List<String>? registro,
  List<String>? cuerpos,
  Map<String, Object?>? pagina,
  http.Response Function(http.Request)? alEscribir,
}) {
  return MockClient((peticion) async {
    final ruta = peticion.url.path;
    registro?.add('${peticion.method} $ruta${peticion.url.hasQuery ? '?${peticion.url.query}' : ''}');
    if (ruta == '/api/auth/yo') return http.Response(_sesion(rol), 200, headers: _cabeceras);
    if (ruta == '/api/empleados' && peticion.method == 'GET') return _json(pagina ?? _pagina());
    if (ruta == '/api/empleados/3' && peticion.method == 'GET') return _json(_detalle());
    if (peticion.method != 'GET') cuerpos?.add(peticion.body);
    return alEscribir?.call(peticion) ?? _json(_detalle(), 201);
  });
}

Future<void> _abrirPantalla(WidgetTester tester, MockClient red, {Size tamano = const Size(2000, 900)}) async {
  tester.view.physicalSize = tamano;
  tester.view.devicePixelRatio = 1;
  addTearDown(tester.view.reset);
  await tester.pumpWidget(
    ProviderScope(
      overrides: [httpClienteProvider.overrideWithValue(red)],
      child: const MaterialApp(home: PantallaEmpleados()),
    ),
  );
  await tester.pumpAndSettle();
}

/// Abre "Ajustar saldo" en la fila de Luis (la segunda).
Future<void> _abrirAjuste(WidgetTester tester) async {
  await tester.tap(find.widgetWithText(OutlinedButton, 'Ajustar saldo').at(1));
  await tester.pumpAndSettle();
}

void main() {
  testWidgets('lista_empleados_con_saldo', (tester) async {
    await _abrirPantalla(tester, _cliente());

    for (final titulo in [
      'Nombre',
      'Cédula',
      'Departamento',
      'Ingreso',
      'Salario',
      'Disponibles',
      'Tomados',
      'En trámite',
      'Acciones',
    ]) {
      expect(find.text(titulo), findsOneWidget, reason: titulo);
    }
    expect(find.text('Luis Pérez'), findsOneWidget);
    expect(find.text('8-3-300'), findsOneWidget);
    expect(find.text('Bodega'), findsNWidgets(2));
    expect(find.text('05/01/2026'), findsNWidgets(2));
    expect(find.text('1500.00'), findsNWidgets(2));
    expect(find.text('8.64'), findsOneWidget);
    expect(find.text('Mostrando 1–2 de 2'), findsOneWidget);
  });

  testWidgets('rrhh_no_ve_datos_laborales_en_su_fila', (tester) async {
    await _abrirPantalla(tester, _cliente());

    // Dos filas (Sara es la sesión y Luis): Datos laborales solo en la de Luis; Ajustar saldo en ambas.
    expect(find.widgetWithText(OutlinedButton, 'Datos laborales'), findsOneWidget);
    expect(find.widgetWithText(OutlinedButton, 'Ajustar saldo'), findsNWidgets(2));
  });

  testWidgets('ajustar_envia_dias_y_motivo_y_recarga', (tester) async {
    final registro = <String>[];
    final cuerpos = <String>[];
    await _abrirPantalla(tester, _cliente(registro: registro, cuerpos: cuerpos));
    registro.clear();

    await _abrirAjuste(tester);
    // El diálogo muestra el historial de ajustes previos.
    expect(find.textContaining('Saldo inicial'), findsOneWidget);

    await tester.enterText(find.widgetWithText(TextFormField, _etiquetaDias), '12.5');
    await tester.enterText(find.widgetWithText(TextFormField, 'Motivo'), 'Saldo inicial migrado');
    await tester.pumpAndSettle();
    expect(find.text('Quedará en 21.14 días.'), findsOneWidget);

    await tester.tap(find.widgetWithText(FilledButton, 'Guardar'));
    await tester.pumpAndSettle();

    expect(registro, [
      'GET /api/empleados/3',
      'POST /api/empleados/3/ajustes',
      'GET /api/empleados?pagina=1&por_pagina=20',
    ]);
    expect(jsonDecode(cuerpos.single), {'dias': '12.5', 'motivo': 'Saldo inicial migrado'});
    expect(find.byType(AlertDialog), findsNothing);
  });

  testWidgets('ajustar_sin_motivo_no_envia', (tester) async {
    final registro = <String>[];
    await _abrirPantalla(tester, _cliente(registro: registro));
    await _abrirAjuste(tester);

    await tester.enterText(find.widgetWithText(TextFormField, _etiquetaDias), '3');
    await tester.enterText(find.widgetWithText(TextFormField, 'Motivo'), '   ');
    await tester.tap(find.widgetWithText(FilledButton, 'Guardar'));
    await tester.pumpAndSettle();

    expect(find.text('Escribe el motivo del ajuste.'), findsOneWidget);
    expect(registro.where((r) => r.startsWith('POST')), isEmpty);
  });

  testWidgets('ajustar_con_dias_cero_o_ilegibles_no_envia', (tester) async {
    final registro = <String>[];
    await _abrirPantalla(tester, _cliente(registro: registro));
    await _abrirAjuste(tester);

    await tester.enterText(find.widgetWithText(TextFormField, 'Motivo'), 'Corrección');
    for (final texto in ['0', 'abc', '']) {
      await tester.enterText(find.widgetWithText(TextFormField, _etiquetaDias), texto);
      await tester.tap(find.widgetWithText(FilledButton, 'Guardar'));
      await tester.pumpAndSettle();
      expect(find.text('Escribe un número de días distinto de 0.'), findsOneWidget, reason: 'con "$texto"');
    }
    expect(registro.where((r) => r.startsWith('POST')), isEmpty);
  });

  testWidgets('coma_decimal_se_envia_como_punto', (tester) async {
    final cuerpos = <String>[];
    await _abrirPantalla(tester, _cliente(cuerpos: cuerpos));
    await _abrirAjuste(tester);

    // También se acepta el signo menos tipográfico (el que muestra la etiqueta).
    await tester.enterText(find.widgetWithText(TextFormField, _etiquetaDias), '−3,25');
    await tester.enterText(find.widgetWithText(TextFormField, 'Motivo'), 'Corrección');
    await tester.tap(find.widgetWithText(FilledButton, 'Guardar'));
    await tester.pumpAndSettle();

    expect(jsonDecode(cuerpos.single), {'dias': '-3.25', 'motivo': 'Corrección'});
  });

  testWidgets('error_de_la_api_se_ve_en_el_dialogo', (tester) async {
    const mensaje = 'Los días deben ser distintos de 0, entre −365 y 365, con máximo 2 decimales.';
    final red = _cliente(alEscribir: (_) => _json({'error': 'dias_invalidos', 'mensaje': mensaje}, 400));
    await _abrirPantalla(tester, red);
    await _abrirAjuste(tester);

    await tester.enterText(find.widgetWithText(TextFormField, _etiquetaDias), '5');
    await tester.enterText(find.widgetWithText(TextFormField, 'Motivo'), 'Prueba');
    await tester.tap(find.widgetWithText(FilledButton, 'Guardar'));
    await tester.pumpAndSettle();

    expect(find.text(mensaje), findsOneWidget);
    expect(find.byType(AlertDialog), findsOneWidget);
  });

  testWidgets('datos_laborales_envia_solo_lo_cambiado', (tester) async {
    final registro = <String>[];
    final cuerpos = <String>[];
    await _abrirPantalla(
      tester,
      _cliente(registro: registro, cuerpos: cuerpos, alEscribir: (_) => _json(<String, Object?>{})),
    );
    registro.clear();

    await tester.tap(find.widgetWithText(OutlinedButton, 'Datos laborales'));
    await tester.pumpAndSettle();
    expect(find.widgetWithText(TextFormField, 'Fecha de ingreso'), findsOneWidget);
    await tester.enterText(find.widgetWithText(TextFormField, 'Salario mensual'), '1600');
    await tester.tap(find.widgetWithText(FilledButton, 'Guardar'));
    await tester.pumpAndSettle();

    expect(registro, ['PUT /api/empleados/3/datos-laborales', 'GET /api/empleados?pagina=1&por_pagina=20']);
    expect(jsonDecode(cuerpos.single), {'salario_mensual': '1600'});
    expect(find.byType(AlertDialog), findsNothing);
  });

  testWidgets('datos_laborales_sin_cambios_no_envia', (tester) async {
    final registro = <String>[];
    await _abrirPantalla(tester, _cliente(registro: registro));

    await tester.tap(find.widgetWithText(OutlinedButton, 'Datos laborales'));
    await tester.pumpAndSettle();
    await tester.tap(find.widgetWithText(FilledButton, 'Guardar'));
    await tester.pumpAndSettle();

    expect(find.text('No hay cambios que guardar.'), findsOneWidget);
    expect(registro.where((r) => r.startsWith('PUT')), isEmpty);
  });

  testWidgets('buscar_pide_la_primera_pagina', (tester) async {
    final registro = <String>[];
    await _abrirPantalla(tester, _cliente(registro: registro, pagina: _pagina(totalPaginas: 3)));

    await tester.tap(find.widgetWithText(TextButton, 'Siguiente'));
    await tester.pumpAndSettle();
    expect(registro.last, 'GET /api/empleados?pagina=2&por_pagina=20');

    await tester.enterText(find.widgetWithText(TextField, 'Buscar'), 'Luis');
    await tester.testTextInput.receiveAction(TextInputAction.search);
    await tester.pumpAndSettle();

    expect(registro.last, 'GET /api/empleados?pagina=1&por_pagina=20&buscar=Luis');
  });

  testWidgets('colaborador_no_entra_a_empleados', (tester) async {
    await tester.pumpWidget(
      ProviderScope(
        overrides: [httpClienteProvider.overrideWithValue(_cliente(rol: 'colaborador'))],
        child: const AplicacionGestio(),
      ),
    );
    await tester.pumpAndSettle();
    final contenedor = ProviderScope.containerOf(tester.element(find.byType(AplicacionGestio)));

    contenedor.read(rutasProvider).go('/empleados');
    await tester.pumpAndSettle();

    expect(find.text('Hola, Sara'), findsOneWidget);
    expect(find.text('Empleados'), findsNothing);
  });

  testWidgets('a_400_800_y_1400_px_no_desborda_y_la_tabla_se_desplaza', (tester) async {
    for (final tamano in const [Size(400, 900), Size(800, 900), Size(1400, 900)]) {
      await _abrirPantalla(tester, _cliente(), tamano: tamano);
      expect(tester.takeException(), isNull, reason: '$tamano');
      expect(find.text('Luis Pérez'), findsOneWidget);
      expect(find.text('Buscar'), findsOneWidget);
      await tester.pumpWidget(const SizedBox());
    }
  });

  testWidgets('la tabla llena el ancho de la tarjeta y muestra las iniciales', (tester) async {
    await _abrirPantalla(tester, _cliente(), tamano: const Size(2400, 900));
    final tarjeta = tester.getSize(find.byType(Card).first).width;
    expect(tester.getSize(find.byType(DataTable)).width, tarjeta);
    expect(find.text('LP'), findsOneWidget);
  });

  testWidgets('buscar_es_un_nodo_de_accesibilidad_propio_y_no_abarca_la_tabla', (tester) async {
    final semantica = tester.ensureSemantics();
    await _abrirPantalla(tester, _cliente());

    final campo = find.widgetWithText(TextField, 'Buscar');
    // El nodo mide lo mismo que el campo: si se fusionara con la tarjeta, mediría lo que toda la tabla.
    expect(tester.getSemantics(campo).rect.size, tester.getSize(campo));
    semantica.dispose();
  });
}
