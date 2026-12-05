// Ayudante de pruebas del Panel de Gerencia: JSON del contrato (§1), una red simulada que registra las peticiones
// y la forma de abrir la aplicación con un rol. Solo se simula la red; providers y widgets son los reales.

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:material_ui/material_ui.dart';

import 'package:app/auth/sesion.dart';
import 'package:app/main.dart';
import 'package:app/navegacion/rutas.dart';

import '../incidencias/apoyo_incidencias.dart';

Map<String, Object?> persona(int id, String nombre) => {'id': id, 'nombre_completo': nombre};
Map<String, Object?> departamento(int id, String nombre) => {'id': id, 'nombre': nombre};

/// Panel completo con datos en las cinco secciones.
Map<String, Object?> panelJson({int anio = 2026, int mes = 11}) => {
  'periodo': {'anio': anio, 'mes': mes, 'desde': '$anio-$mes-01', 'hasta': '$anio-$mes-30'},
  'hoy': '2026-12-05',
  'departamentos': [departamento(3, 'Operaciones'), departamento(4, 'Ventas')],
  'fuera_hoy': [
    {
      'departamento': departamento(3, 'Operaciones'),
      'vacaciones': [persona(1, 'Ana Pérez'), persona(2, 'Beto Ruiz')],
      'permisos': [persona(3, 'Carla Díaz')],
      'ausencias': <Object?>[],
    },
  ],
  'ranking': [
    {
      'persona': persona(1, 'Ana Pérez'),
      'departamento': departamento(3, 'Operaciones'),
      'ausencias_justificadas': 2,
      'ausencias_injustificadas': 1,
      'tardanzas': 3,
      'minutos_tardanza': 75,
      'dias_permiso': '1.00',
      'horas_permiso': '3.50',
    },
    {
      'persona': persona(9, 'Sin Depto'),
      'departamento': null,
      'ausencias_justificadas': 0,
      'ausencias_injustificadas': 4,
      'tardanzas': 0,
      'minutos_tardanza': 0,
      'dias_permiso': '0.00',
      'horas_permiso': '0.00',
    },
  ],
  'horas_extra': [
    {'departamento': 'Operaciones', 'horas': '12.50', 'monto_pagado': '180.25'},
  ],
  'saldos': {
    'mas_de_30': [
      {'persona': persona(1, 'Ana Pérez'), 'departamento': departamento(3, 'Operaciones'), 'disponibles': '34.50'},
    ],
    'negativos': [
      {'persona': persona(2, 'Beto Ruiz'), 'departamento': departamento(3, 'Operaciones'), 'disponibles': '-2.00'},
      {'persona': persona(5, 'Eva Gil'), 'departamento': departamento(4, 'Ventas'), 'disponibles': '-1.00'},
      {'persona': persona(6, 'Fito Sin'), 'departamento': null, 'disponibles': '-0.50'},
    ],
  },
  'pendientes': {
    'total': 5,
    'mas_de_2_dias': 2,
    'antiguas': [
      {
        'id': 40,
        'persona': persona(1, 'Ana Pérez'),
        'departamento': departamento(3, 'Operaciones'),
        'tipo': 'vacaciones',
        'estado': 'pendiente_rrhh',
        'enviada_en': '2026-12-01T13:00:00.000Z',
        'dias_esperando': 4,
      },
      {
        'id': 41,
        'persona': persona(2, 'Beto Ruiz'),
        'departamento': departamento(3, 'Operaciones'),
        'tipo': 'permiso_horas',
        'estado': 'pendiente_supervisor',
        'enviada_en': '2026-12-02T20:30:00.000Z',
        'dias_esperando': 2,
      },
    ],
  },
};

/// Panel sin nada en las cinco secciones.
Map<String, Object?> panelVacioJson() => {
  ...panelJson(),
  'fuera_hoy': <Object?>[],
  'ranking': <Object?>[],
  'horas_extra': <Object?>[],
  'saldos': {'mas_de_30': <Object?>[], 'negativos': <Object?>[]},
  'pendientes': {'total': 0, 'mas_de_2_dias': 0, 'antiguas': <Object?>[]},
};

/// Abre la aplicación como `rol` con una red simulada; `alPanel` responde a `GET /api/gerencia/panel`.
Future<ProviderContainer> abrirComo(
  WidgetTester tester,
  String rol, {
  http.Response Function(http.Request peticion)? alPanel,
  Size tamano = const Size(1280, 1600),
  List<http.Request>? peticiones,
}) async {
  tester.view.physicalSize = tamano;
  tester.view.devicePixelRatio = 1;
  // La fuente Ahem de flutter_test es más ancha que la real: se compensa como en las otras pruebas de barra.
  tester.platformDispatcher.textScaleFactorTestValue = 0.5;
  addTearDown(tester.view.reset);
  addTearDown(tester.platformDispatcher.clearTextScaleFactorTestValue);
  final cliente = MockClient((peticion) async {
    peticiones?.add(peticion);
    final ruta = peticion.url.path;
    if (ruta == '/api/auth/yo') return http.Response(sesionJson(rol), 200, headers: cabecerasJson);
    if (ruta == '/api/gerencia/panel') return (alPanel ?? (_) => respuestaJson(panelJson()))(peticion);
    return respuestaJson([]);
  });
  await tester.pumpWidget(
    ProviderScope(overrides: [httpClienteProvider.overrideWithValue(cliente)], child: const AplicacionGestio()),
  );
  await tester.pumpAndSettle();
  return ProviderScope.containerOf(tester.element(find.byType(AplicacionGestio)));
}

/// Abre el panel directamente (la sesión ya está resuelta).
Future<void> abrirPanelComo(
  WidgetTester tester,
  String rol, {
  http.Response Function(http.Request peticion)? alPanel,
  Size tamano = const Size(1280, 1600),
  List<http.Request>? peticiones,
}) async {
  final contenedor = await abrirComo(tester, rol, alPanel: alPanel, tamano: tamano, peticiones: peticiones);
  contenedor.read(rutasProvider).go('/gerencia');
  await tester.pumpAndSettle();
}
