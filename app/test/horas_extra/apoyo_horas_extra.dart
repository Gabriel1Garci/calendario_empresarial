// Ayudante de pruebas de Horas extra: JSON de la API simulada, una red simulada con registro de peticiones y la
// forma de abrir la pantalla. Solo se simula la red; providers y widgets son los reales.

import 'dart:convert';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:material_ui/material_ui.dart';

import 'package:app/auth/sesion.dart';
import 'package:app/horas_extra/pantalla_horas_extra.dart';

import '../incidencias/apoyo_incidencias.dart';

/// Un tramo del desglose como lo envía la API.
Map<String, Object?> tramoJson({
  String fecha = '2027-03-08',
  String inicio = '2027-03-08T17:00:00',
  String fin = '2027-03-08T18:00:00',
  String horas = '1',
  String periodo = 'diurno',
  String tipoDia = 'laborable',
  String factor33 = '1.25',
  String factorTotal = '1.25',
  bool excede = false,
  String? monto = '6.25',
}) => {
  'fecha': fecha,
  'inicio': inicio,
  'fin': fin,
  'horas': horas,
  'periodo': periodo,
  'tipo_dia': tipoDia,
  'factor_art33': factor33,
  'recargo_dia': '0',
  'excede_tope': excede,
  'factor_total': factorTotal,
  'monto': monto,
};

/// Desglose de 3 h: 1 h a 1.25 y 2 h a 1.50 (21.25 en total).
Map<String, Object?> desgloseJson({
  List<Map<String, Object?>>? tramos,
  String totalHoras = '3',
  String? totalMonto = '21.25',
  List<String> advertencias = const [],
}) => {
  'tramos':
      tramos ??
      [
        tramoJson(),
        tramoJson(
          inicio: '2027-03-08T18:00:00',
          fin: '2027-03-08T20:00:00',
          horas: '2',
          periodo: 'nocturno',
          factor33: '1.5',
          factorTotal: '1.5',
          monto: '15',
        ),
      ],
  'total_horas': totalHoras,
  'total_monto': totalMonto,
  'advertencias': advertencias,
};

/// Un registro de horas extra como lo envía la API.
Map<String, Object?> horasExtraJson({
  int id = 1,
  String estado = 'pendiente_supervisor',
  String inicio = '2027-03-08T17:00:00',
  String fin = '2027-03-08T20:00:00',
  String? motivoRechazo,
  Object? desglose = 'por_defecto',
  int personaId = 1,
}) => {
  'id': id,
  'persona': {'id': personaId, 'nombre_completo': 'Ana Prueba'},
  'departamento': {'id': 1, 'nombre': 'Ventas'},
  'inicio': inicio,
  'fin': fin,
  'comentario': null,
  'estado': estado,
  'motivo_rechazo': motivoRechazo,
  'desglose': desglose == 'por_defecto' ? (estado == 'rechazada' ? null : desgloseJson()) : desglose,
  'registrada_en': '2027-03-09T14:05:00.123',
};

/// API simulada: registra cada petición y cuerpo; `mias` crece cuando se registra algo.
class RedHorasExtra {
  final String rol;
  final List<Map<String, Object?>> mias;
  Future<http.Response> Function(http.Request)? alRegistrar;

  /// Cuántas veces seguidas falla `GET /horas-extra/mias` antes de responder bien.
  int fallasDeMias;

  final registro = <String>[];
  final cuerpos = <Map<String, dynamic>>[];

  RedHorasExtra({this.rol = 'colaborador', List<Map<String, Object?>>? mias, this.alRegistrar, this.fallasDeMias = 0})
    : mias = mias ?? [];

  /// Cuántas veces se hizo esa petición ("GET /api/horas-extra/mias").
  int veces(String peticion) => registro.where((r) => r == peticion).length;

  Future<http.Response> _registrar(http.Request peticion) async {
    final cuerpo = jsonDecode(peticion.body) as Map<String, dynamic>;
    cuerpos.add(cuerpo);
    if (alRegistrar != null) return alRegistrar!(peticion);
    final creada = horasExtraJson(
      id: mias.length + 100,
      inicio: cuerpo['inicio'] as String,
      fin: cuerpo['fin'] as String,
    );
    mias.insert(0, creada);
    return respuestaJson(creada, 201);
  }

  MockClient get cliente => MockClient((peticion) async {
    final ruta = peticion.url.path;
    registro.add('${peticion.method} $ruta');
    switch (ruta) {
      case '/api/auth/yo':
        return http.Response(sesionJson(rol), 200, headers: cabecerasJson);
      case '/api/horas-extra/mias':
        if (fallasDeMias > 0) {
          fallasDeMias--;
          return respuestaJson({'error': 'interno', 'mensaje': 'Falló.'}, 500);
        }
        return respuestaJson(mias);
      case '/api/horas-extra' when peticion.method == 'POST':
        return _registrar(peticion);
    }
    return respuestaJson({'error': 'no_encontrado', 'mensaje': 'No existe.'}, 404);
  });
}

/// Abre la pantalla con la red simulada, el tamaño de ventana y el "hoy" dados.
Future<void> abrirHorasExtra(WidgetTester tester, RedHorasExtra red, {Size tamano = const Size(1280, 800), DateTime? hoy}) async {
  tester.view.physicalSize = tamano;
  tester.view.devicePixelRatio = 1;
  addTearDown(tester.view.reset);
  final contenedor = ProviderContainer(overrides: [httpClienteProvider.overrideWithValue(red.cliente)]);
  addTearDown(contenedor.dispose);
  await contenedor.read(sesionProvider.future);
  await tester.pumpWidget(
    UncontrolledProviderScope(
      container: contenedor,
      child: MaterialApp(home: PantallaHorasExtra(hoy: hoy ?? hoyDePrueba)),
    ),
  );
  await tester.pumpAndSettle();
}

Finder desplegableInicio() => find.widgetWithText(DropdownButtonFormField<String>, 'Hora de inicio');

Finder desplegableFin() => find.widgetWithText(DropdownButtonFormField<String>, 'Hora de fin');

Finder casillaDiaSiguiente() => find.widgetWithText(CheckboxListTile, 'Termina al día siguiente');

Finder botonRegistrarHorasExtra() => find.widgetWithText(FilledButton, 'Registrar');

/// Abre el desplegable de hora y elige una; la lista de 48 horas es larga, así que se desplaza hasta ella.
Future<void> elegirHora(WidgetTester tester, Finder desplegable, String hora) async {
  await tocar(tester, desplegable);
  final lista = find.byType(ListView).last;
  final opcion = find.descendant(of: lista, matching: find.text(hora));
  await tester.dragUntilVisible(opcion.hitTestable(), lista, const Offset(0, -150));
  await tester.tap(opcion.hitTestable());
  await tester.pumpAndSettle();
}

/// Elige fecha de hoy y las horas dadas (y la casilla si se pide).
Future<void> llenar(WidgetTester tester, {required String inicio, required String fin, bool diaSiguiente = false}) async {
  await elegirFechaDeHoy(tester, 'Fecha');
  await elegirHora(tester, desplegableInicio(), inicio);
  await elegirHora(tester, desplegableFin(), fin);
  if (diaSiguiente) await tocar(tester, casillaDiaSiguiente());
}
