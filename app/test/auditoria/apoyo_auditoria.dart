// Ayudante de pruebas de Auditoría: JSON del contrato (§2), una red simulada que registra las peticiones y la forma
// de abrir la pantalla con un rol. Solo se simula la red; providers y widgets son los reales.

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:material_ui/material_ui.dart';

import 'package:app/auth/sesion.dart';
import 'package:app/main.dart';
import 'package:app/navegacion/rutas.dart';

import '../incidencias/apoyo_incidencias.dart';

/// Un evento como lo envía la API; por defecto, una aprobación de RRHH con valores.
Map<String, Object?> eventoJson({
  int id = 981,
  String fechaHora = '2026-12-05T14:22:10.123Z',
  String accion = 'solicitud_aprobada',
  String accionTexto = 'Solicitud aprobada',
  String categoria = 'solicitudes',
  Map<String, Object?>? actor = const {'id': 5, 'nombre_completo': 'Rosa Recursos', 'rol': 'rrhh'},
  Map<String, Object?>? enNombreDe,
  String? ip = '127.0.0.1',
  Object? valorAnterior = const {'estado': 'pendiente_rrhh'},
  Object? valorNuevo = const {'estado': 'aprobada'},
}) => {
  'id': id,
  'fecha_hora': fechaHora,
  'accion': accion,
  'accion_texto': accionTexto,
  'categoria': categoria,
  'entidad': 'solicitud',
  'entidad_id': '40',
  'actor': actor,
  'en_nombre_de': enNombreDe,
  'ip': ip,
  'valor_anterior': valorAnterior,
  'valor_nuevo': valorNuevo,
};

/// Página de la respuesta de `GET /api/auditoria`.
Map<String, Object?> paginaJson(List<Map<String, Object?>> eventos, {int pagina = 1, int totalPaginas = 1}) => {
  'eventos': eventos,
  'pagina': pagina,
  'por_pagina': 20,
  'total': eventos.length,
  'total_paginas': totalPaginas,
};

const personasJson = [
  {'id': 12, 'nombre_completo': 'Ana Pérez', 'rol': 'colaborador'},
  {'id': 5, 'nombre_completo': 'Rosa Recursos', 'rol': 'rrhh'},
];

/// Abre Auditoría como `rol`. `alEventos` responde a `GET /api/auditoria` (por defecto, un evento).
Future<ProviderContainer> abrirAuditoriaComo(
  WidgetTester tester,
  String rol, {
  http.Response Function(http.Request peticion)? alEventos,
  http.Response Function(http.Request peticion)? alPersonas,
  List<http.Request>? peticiones,
  Size tamano = const Size(1280, 1600),
  bool irAAuditoria = true,
}) async {
  tester.view.physicalSize = tamano;
  tester.view.devicePixelRatio = 1;
  // La fuente Ahem de flutter_test es más ancha que la real: se compensa como en las otras pruebas.
  tester.platformDispatcher.textScaleFactorTestValue = 0.5;
  addTearDown(tester.view.reset);
  addTearDown(tester.platformDispatcher.clearTextScaleFactorTestValue);
  final cliente = MockClient((peticion) async {
    peticiones?.add(peticion);
    final ruta = peticion.url.path;
    if (ruta == '/api/auth/yo') return http.Response(sesionJson(rol), 200, headers: cabecerasJson);
    if (ruta == '/api/auditoria/personas') return (alPersonas ?? (_) => respuestaJson(personasJson))(peticion);
    if (ruta == '/api/auditoria') {
      return (alEventos ?? (_) => respuestaJson(paginaJson([eventoJson()])))(peticion);
    }
    return respuestaJson([]);
  });
  await tester.pumpWidget(
    ProviderScope(overrides: [httpClienteProvider.overrideWithValue(cliente)], child: const AplicacionGestio()),
  );
  await tester.pumpAndSettle();
  final contenedor = ProviderScope.containerOf(tester.element(find.byType(AplicacionGestio)));
  if (irAAuditoria) {
    contenedor.read(rutasProvider).go('/auditoria');
    await tester.pumpAndSettle();
  }
  return contenedor;
}
