// Ayudante de pruebas de Ausencias y tardanzas: JSON de la API simulada, una red simulada con registro de
// peticiones y la forma de abrir la pantalla. Solo se simula la red; providers y widgets son los reales.

import 'dart:convert';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:material_ui/material_ui.dart';

import 'package:app/auth/sesion.dart';
import 'package:app/incidencias/pantalla_incidencias.dart';

const cabecerasJson = {'content-type': 'application/json; charset=utf-8'};

/// "Hoy" fijo de las pruebas: así el selector de fechas siempre abre en un día conocido.
final hoyDePrueba = DateTime(2027, 3, 10);

http.Response respuestaJson(Object? cuerpo, [int estado = 200]) =>
    http.Response(jsonEncode(cuerpo), estado, headers: cabecerasJson);

String sesionJson(String rol, {int id = 1}) => jsonEncode({
  'id': id,
  'nombre': 'Ana',
  'apellido': 'Prueba',
  'cedula': '8-1-100',
  'correo': 'ana@empresa.com',
  'rol': rol,
  'departamento_id': 1,
  'fecha_ingreso': null,
  'salario_mensual': null,
  'debe_cambiar_contrasena': false,
  'bloqueado': false,
  'activo': true,
});

/// Una incidencia como la envía la API.
Map<String, Object?> incidenciaJson({
  int id = 1,
  String tipo = 'ausencia',
  String estado = 'registrada',
  int personaId = 1,
  String persona = 'Ana Prueba',
  int registradaPorId = 1,
  String registradaPor = 'Ana Prueba',
  List<String> dias = const ['2027-03-08'],
  String? horaLlegada,
  int? minutos,
  String? motivo = 'Enfermedad',
  String? comentario,
}) => {
  'id': id,
  'tipo': tipo,
  'persona': {'id': personaId, 'nombre_completo': persona},
  'departamento': {'id': 1, 'nombre': 'Ventas'},
  'fecha_inicio': dias.first,
  'fecha_fin': dias.last,
  'dias': tipo == 'ausencia' ? dias : [dias.first],
  'hora_llegada': horaLlegada,
  'minutos': minutos,
  'motivo': motivo,
  'comentario': comentario,
  'estado': estado,
  'registrada_por': {'id': registradaPorId, 'nombre_completo': registradaPor},
  'creada_en': '2027-03-09T14:05:00.123',
};

/// Un empleado como lo envía `GET /api/empleados`.
Map<String, Object?> empleadoJson(int id, String nombre) => {
  'id': id,
  'nombre_completo': nombre,
  'cedula': '8-$id-300',
  'rol': 'colaborador',
  'departamento': {'id': 1, 'nombre': 'Ventas'},
  'fecha_ingreso': '2026-01-05',
  'salario_mensual': '1500.00',
  'saldo': {
    'acumulados': '30',
    'tomados': '0',
    'en_tramite': '0',
    'ajustes': '0',
    'disponibles': '30',
    'disponibles_enteros': 30,
  },
};

/// API simulada: registra cada petición y cuerpo; `mias` crece cuando se registra algo.
class RedIncidencias {
  final String rol;
  final List<Map<String, Object?>> mias;
  final List<Map<String, Object?>> departamento;
  bool departamentoFalla;

  /// Cuántas veces seguidas falla `GET /incidencias/mias` antes de responder bien.
  int fallasDeMias;
  Future<http.Response> Function(http.Request)? alRegistrar;

  /// Resultado de buscar empleados, según el texto buscado.
  Future<List<Map<String, Object?>>> Function(String texto)? alBuscar;

  final registro = <String>[];
  final cuerpos = <Map<String, dynamic>>[];

  RedIncidencias({
    this.rol = 'colaborador',
    List<Map<String, Object?>>? mias,
    List<Map<String, Object?>>? departamento,
    this.departamentoFalla = false,
    this.fallasDeMias = 0,
    this.alRegistrar,
    this.alBuscar,
  }) : mias = mias ?? [],
       departamento = departamento ?? [];

  /// Cuántas peticiones con ese texto ("GET /api/incidencias/mias") se hicieron.
  int veces(String peticion) => registro.where((r) => r == peticion).length;

  Future<http.Response> _registrar(http.Request peticion) async {
    final cuerpo = jsonDecode(peticion.body) as Map<String, dynamic>;
    cuerpos.add(cuerpo);
    if (alRegistrar != null) return alRegistrar!(peticion);
    final tardanza = cuerpo['tipo'] == 'tardanza';
    final creada = incidenciaJson(
      id: mias.length + 100,
      tipo: cuerpo['tipo'] as String,
      dias: [cuerpo['fecha_inicio'] as String],
      horaLlegada: cuerpo['hora_llegada'] as String?,
      minutos: tardanza ? 90 : null,
      motivo: cuerpo['motivo_otro'] as String? ?? 'Enfermedad',
      estado: cuerpo['decision'] as String? ?? 'registrada',
    );
    mias.insert(0, creada);
    return respuestaJson(creada, 201);
  }

  MockClient get cliente => MockClient((peticion) async {
    final ruta = peticion.url.path;
    final consulta = peticion.url.hasQuery ? '?${peticion.url.query}' : '';
    registro.add('${peticion.method} $ruta$consulta');
    switch (ruta) {
      case '/api/auth/yo':
        return http.Response(sesionJson(rol), 200, headers: cabecerasJson);
      case '/api/catalogos/motivos':
        return respuestaJson([
          {'id': 1, 'nombre': 'Enfermedad', 'activo': true},
          {'id': 2, 'nombre': 'Trámite personal', 'activo': true},
          {'id': 3, 'nombre': 'Motivo viejo', 'activo': false},
        ]);
      case '/api/incidencias/mias':
        if (fallasDeMias > 0) {
          fallasDeMias--;
          return respuestaJson({'error': 'interno', 'mensaje': 'Falló.'}, 500);
        }
        return respuestaJson(mias);
      case '/api/incidencias/departamento':
        if (departamentoFalla) return respuestaJson({'error': 'interno', 'mensaje': 'Falló.'}, 500);
        return respuestaJson(departamento);
      case '/api/empleados':
        final texto = peticion.url.queryParameters['buscar'] ?? '';
        final encontrados = await (alBuscar?.call(texto) ?? Future.value(<Map<String, Object?>>[]));
        return respuestaJson({
          'empleados': encontrados,
          'pagina': 1,
          'por_pagina': 10,
          'total': encontrados.length,
          'total_paginas': 1,
        });
      case '/api/incidencias' when peticion.method == 'POST':
        return _registrar(peticion);
    }
    return respuestaJson({'error': 'no_encontrado', 'mensaje': 'No existe.'}, 404);
  });
}

/// Abre la pantalla con la red simulada y el tamaño de ventana dado.
Future<void> abrirIncidencias(WidgetTester tester, RedIncidencias red, {Size tamano = const Size(1280, 800)}) async {
  tester.view.physicalSize = tamano;
  tester.view.devicePixelRatio = 1;
  addTearDown(tester.view.reset);
  // La sesión se carga antes de abrir la pantalla, como en la app real; si no, el historial se pediría dos veces.
  final contenedor = ProviderContainer(overrides: [httpClienteProvider.overrideWithValue(red.cliente)]);
  addTearDown(contenedor.dispose);
  await contenedor.read(sesionProvider.future);
  await tester.pumpWidget(
    UncontrolledProviderScope(
      container: contenedor,
      child: MaterialApp(home: PantallaIncidencias(hoy: hoyDePrueba)),
    ),
  );
  await tester.pumpAndSettle();
}

/// Lleva el widget a la vista y lo pulsa.
Future<void> tocar(WidgetTester tester, Finder objetivo) async {
  await tester.ensureVisible(objetivo);
  await tester.pumpAndSettle();
  await tester.tap(objetivo);
  await tester.pumpAndSettle();
}

/// Abre el selector de fechas del campo y confirma el día que ofrece (hoy).
Future<void> elegirFechaDeHoy(WidgetTester tester, String etiqueta) async {
  await tocar(tester, find.widgetWithText(TextFormField, etiqueta));
  await tester.tap(find.text('OK'));
  await tester.pumpAndSettle();
}

/// Abre un desplegable y elige la opción.
Future<void> elegirOpcion(WidgetTester tester, Finder desplegable, String opcion) async {
  await tocar(tester, desplegable);
  await tester.tap(find.text(opcion).last);
  await tester.pumpAndSettle();
}

Finder desplegableDeMotivo() => find.widgetWithText(DropdownButtonFormField<int>, 'Motivo');

Finder botonRegistrar() => find.widgetWithText(FilledButton, 'Registrar');

/// Escribe en el campo con esa etiqueta.
Future<void> escribir(WidgetTester tester, String etiqueta, String texto) async {
  final campo = find.widgetWithText(TextFormField, etiqueta);
  await tester.ensureVisible(campo);
  await tester.pumpAndSettle();
  await tester.enterText(campo, texto);
  await tester.pumpAndSettle();
}

/// Texto que tiene escrito el campo con esa etiqueta.
String textoDelCampo(WidgetTester tester, String etiqueta) =>
    tester.widget<TextFormField>(find.widgetWithText(TextFormField, etiqueta)).controller!.text;
