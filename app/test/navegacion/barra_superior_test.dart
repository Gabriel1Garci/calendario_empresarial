// Pruebas de la barra superior de RRHH: con 1280 px de ancho todas las opciones deben poder pulsarse y
// Departamentos, Feriados y Catálogos viven dentro del desplegable "Organización".

import 'dart:convert';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:material_ui/material_ui.dart';

import 'package:app/auth/sesion.dart';
import 'package:app/main.dart';
import 'package:app/navegacion/barra_superior.dart';

const _cabeceras = {'content-type': 'application/json; charset=utf-8'};

String _sesionRrhh() => jsonEncode({
  'id': 1,
  'nombre': 'Ana',
  'apellido': 'Prueba',
  'cedula': '8-1-100',
  'correo': 'ana@empresa.com',
  'rol': 'rrhh',
  'departamento_id': null,
  'fecha_ingreso': null,
  'salario_mensual': null,
  'debe_cambiar_contrasena': false,
  'bloqueado': false,
  'activo': true,
});

MockClient _cliente({String nombreEmpresa = 'Comercial Istmo S.A.'}) => MockClient((peticion) async {
  if (peticion.url.path == '/api/auth/yo') return http.Response(_sesionRrhh(), 200, headers: _cabeceras);
  if (peticion.url.path == '/api/empresa') {
    return http.Response(jsonEncode({'nombre': nombreEmpresa}), 200, headers: _cabeceras);
  }
  return http.Response('[]', 200, headers: _cabeceras);
});

/// `escalaDeTexto` 0.5 compensa la fuente Ahem de flutter_test, que pinta ~2x más ancho que las fuentes reales:
/// así el ancho de la barra se parece al de un navegador de verdad.
Future<void> _abrirComoRrhh(
  WidgetTester tester,
  Size tamano, {
  double escalaDeTexto = 1,
  String nombreEmpresa = 'Comercial Istmo S.A.',
}) async {
  tester.view.physicalSize = tamano;
  tester.view.devicePixelRatio = 1;
  tester.platformDispatcher.textScaleFactorTestValue = escalaDeTexto;
  addTearDown(tester.view.reset);
  addTearDown(tester.platformDispatcher.clearTextScaleFactorTestValue);
  await tester.pumpWidget(
    ProviderScope(
      overrides: [httpClienteProvider.overrideWithValue(_cliente(nombreEmpresa: nombreEmpresa))],
      child: const AplicacionGestio(),
    ),
  );
  await tester.pumpAndSettle();
}

void main() {
  testWidgets('rrhh_a_1280_ve_mis_solicitudes_y_aprobaciones_y_llega_a_departamentos_por_organizacion', (tester) async {
    await _abrirComoRrhh(tester, const Size(1280, 800), escalaDeTexto: 0.5);

    for (final etiqueta in ['Inicio', 'Usuarios', 'Organización', 'Mis solicitudes', 'Aprobaciones']) {
      expect(find.text(etiqueta).hitTestable(), findsOneWidget, reason: '$etiqueta debe estar a la vista');
    }
    expect(find.widgetWithText(TextButton, 'Departamentos'), findsNothing);

    await tester.tap(find.text('Organización'));
    await tester.pumpAndSettle();
    expect(find.text('Feriados').hitTestable(), findsOneWidget);
    expect(find.text('Catálogos').hitTestable(), findsOneWidget);
    expect(find.text('Empleados').hitTestable(), findsOneWidget);
    await tester.tap(find.text('Departamentos'));
    await tester.pumpAndSettle();
    expect(find.text('Nuevo departamento'), findsOneWidget);
  });

  testWidgets('la_barra_muestra_el_nombre_de_la_empresa_y_no_el_respaldo', (tester) async {
    await _abrirComoRrhh(tester, const Size(1280, 800), escalaDeTexto: 0.5);

    expect(find.text('Comercial Istmo S.A.'), findsOneWidget);
    expect(find.text('Gestio Libre'), findsNothing);
    // El menú conserva su sitio: sigue a la vista.
    expect(find.text('Organización').hitTestable(), findsOneWidget);
  });

  testWidgets('nombre_de_80_caracteres_se_corta_con_puntos_suspensivos_sin_desbordar', (tester) async {
    final largo = List.filled(8, 'Comercial1.').join(' ').substring(0, 80);
    await _abrirComoRrhh(tester, const Size(1280, 800), escalaDeTexto: 0.5, nombreEmpresa: largo);

    expect(tester.takeException(), isNull);
    expect(tester.widget<Text>(find.text(largo)).overflow, TextOverflow.ellipsis);
    expect(find.text('Organización').hitTestable(), findsOneWidget);
  });

  testWidgets('menu_angosto_sigue_listando_todas_las_pantallas_en_un_solo_popup', (tester) async {
    await _abrirComoRrhh(tester, const Size(700, 800));

    await tester.tap(find.byTooltip('Menú'));
    await tester.pumpAndSettle();
    for (final etiqueta in ['Departamentos', 'Feriados', 'Catálogos', 'Empleados', 'Mis solicitudes', 'Aprobaciones']) {
      expect(find.text(etiqueta), findsOneWidget);
    }
  });

  test('calendario_va_despues_de_inicio_y_solo_para_quien_lo_tiene', () {
    List<String> etiquetas(String rol) => [for (final e in entradasMenu(rol)) e.etiqueta];

    for (final rol in ['colaborador', 'supervisor', 'rrhh', 'gerencia']) {
      final lista = etiquetas(rol);
      expect(lista.indexOf('Calendario'), lista.indexOf('Inicio') + 1, reason: rol);
    }
    expect(etiquetas('admin'), isNot(contains('Calendario')));
    expect(entradasMenu('gerencia').map((e) => e.ruta), ['/', '/calendario', '/gerencia']);
  });
}
