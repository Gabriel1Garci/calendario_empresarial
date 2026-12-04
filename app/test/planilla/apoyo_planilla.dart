// Ayudante de pruebas de Planilla: JSON de la API simulada (según el contrato), una red simulada que registra las
// peticiones y la forma de abrir la pantalla. Solo se simula la red; providers y widgets son los reales.

import 'dart:convert';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:material_ui/material_ui.dart';

import 'package:app/auth/sesion.dart';
import 'package:app/descargas/guardar_archivo.dart';
import 'package:app/planilla/pantalla_planilla.dart';

import '../incidencias/apoyo_incidencias.dart';

/// Falso de la descarga: recuerda lo que se pidió guardar.
class GuardarArchivoFalso implements GuardarArchivo {
  final guardados = <({String nombre, List<int> bytes, String tipoMime})>[];

  @override
  Future<void> guardar(String nombre, List<int> bytes, String tipoMime) async {
    guardados.add((nombre: nombre, bytes: bytes, tipoMime: tipoMime));
  }
}

Map<String, Object?> personaJson(int id, String nombre) => {'id': id, 'nombre_completo': nombre};

/// Una fila de la tabla como la envía la API.
Map<String, Object?> reciboResumenJson({
  int id = 12,
  String nombre = 'Ana Pérez',
  String cedula = '8-123-456',
  String? departamento = 'Operaciones',
  String? salario = '880.00',
  String dias = '11.00',
  Map<String, String> conceptos = const {
    'salario_ordinario': '320.00',
    'vacaciones': '120.00',
    'css': '42.90',
    'seguro_educativo': '5.50',
    'isr': '2.54',
  },
  String ingresos = '440.00',
  String descuentos = '0.00',
  String deducciones = '50.94',
  String neto = '389.06',
  List<String> advertencias = const [],
}) => {
  'persona': {'id': id, 'nombre_completo': nombre, 'cedula': cedula},
  'departamento': departamento,
  'salario_mensual': salario,
  'dias_pagables': dias,
  'conceptos': conceptos,
  'total_ingresos': ingresos,
  'total_descuentos': descuentos,
  'deducciones': deducciones,
  'neto': neto,
  'advertencias': advertencias,
};

/// Planilla con tres personas: Ana (completa), Beto (sin salario ni departamento) y Carla (neto negativo).
Map<String, Object?> detalleJson({
  int id = 7,
  String estado = 'borrador',
  String etiqueta = '1–15 oct 2026',
  String inicio = '2026-10-01',
  String ingresos = '1000.00',
  String descuentos = '30.00',
  String deducciones = '110.94',
  String neto = '859.06',
  List<Map<String, Object?>>? recibos,
}) => {
  'id': id,
  'tipo': 'quincena',
  'etiqueta': etiqueta,
  'inicio': inicio,
  'fin': '2026-10-15',
  'estado': estado,
  'totales': {'ingresos': ingresos, 'descuentos': descuentos, 'deducciones': deducciones, 'neto': neto},
  'avisos': {
    'sin_salario': [personaJson(13, 'Beto Soto')],
    'sin_departamento': [personaJson(13, 'Beto Soto')],
    'neto_negativo': [personaJson(14, 'Carla Ruiz')],
    'quincenas_sin_cerrar': <String>[],
  },
  'recibos':
      recibos ??
      [
        reciboResumenJson(),
        reciboResumenJson(
          id: 13,
          nombre: 'Beto Soto',
          cedula: '8-200-300',
          departamento: null,
          salario: null,
          dias: '0',
          conceptos: const {},
          ingresos: '0.00',
          deducciones: '0.00',
          neto: '0.00',
          advertencias: const ['Sin salario: no se calculó.'],
        ),
        reciboResumenJson(
          id: 14,
          nombre: 'Carla Ruiz',
          cedula: '4-55-66',
          departamento: 'Ventas',
          ingresos: '100.00',
          descuentos: '30.00',
          deducciones: '60.00',
          neto: '-10.00',
        ),
      ],
};

Map<String, Object?> resumenJson({int id = 7, String estado = 'borrador', String etiqueta = '1–15 oct 2026'}) => {
  'id': id,
  'tipo': 'quincena',
  'etiqueta': etiqueta,
  'inicio': '2026-10-01',
  'fin': '2026-10-15',
  'estado': estado,
};

/// El recibo de Ana: una línea con 2 registros de origen (horas extra) y un bono.
Map<String, Object?> reciboJson({
  String estado = 'borrador',
  List<Map<String, Object?>> bonos = const [
    {'id': 3, 'concepto': 'Productividad', 'monto': '50.00'},
  ],
}) => {
  'planilla': resumenJson(estado: estado),
  'empresa': {'nombre': 'Gestio Libre S.A.', 'ruc': ''},
  'persona': {
    'nombre_completo': 'Ana Pérez',
    'cedula': '8-123-456',
    'departamento': 'Operaciones',
    'fecha_ingreso': '2024-03-01',
  },
  'salario_mensual': '880.00',
  'tipo_jornada': 'diurna',
  'dias_pagables': '11.00',
  'lineas': [
    {
      'clase': 'salario_ordinario',
      'tipo': 'ingreso',
      'concepto': 'Salario ordinario',
      'cantidad': '11.00',
      'monto': '320.00',
      'quincena_origen': null,
      'detalle': null,
      'origenes': {'cantidad_registros': 0, 'registros': <Object>[]},
    },
    {
      'clase': 'horas_extra',
      'tipo': 'ingreso',
      'concepto': 'Horas extra',
      'cantidad': '3',
      'monto': '21.25',
      'quincena_origen': null,
      'detalle': null,
      'origenes': {
        'cantidad_registros': 2,
        'registros': [
          {'tipo_registro': 'tramo_horas_extra', 'registro_id': 5, 'fecha': '2026-10-05', 'con_efecto': true},
          {'tipo_registro': 'tramo_horas_extra', 'registro_id': 6, 'fecha': '2026-10-06', 'con_efecto': true},
        ],
      },
    },
    {
      'clase': 'css',
      'tipo': 'deduccion',
      'concepto': 'Seguro social',
      'cantidad': null,
      'monto': '42.90',
      'quincena_origen': null,
      'detalle': null,
      'origenes': {'cantidad_registros': 0, 'registros': <Object>[]},
    },
  ],
  'bonos': bonos,
  'total_ingresos': '440.00',
  'total_descuentos': '0.00',
  'base_gravable': '440.00',
  'css': '42.90',
  'seguro_educativo': '5.50',
  'isr': '2.54',
  'neto': '389.06',
  'saldo_vacaciones': null,
  'advertencias': <String>[],
};

Map<String, Object?> configuracionJson() => {
  'dias_por_mes': '30',
  'dias_por_quincena': '15',
  'porcentaje_css': '0.0975',
  'porcentaje_seguro_educativo': '0.0125',
  'meses_proyeccion_isr': '13',
  'quincenas_por_anio': '26',
  'tabla_isr': [
    {'desde': '0', 'hasta': '11000', 'base': '0', 'porcentaje': '0'},
    {'desde': '11000', 'hasta': '50000', 'base': '0', 'porcentaje': '0.15'},
    {'desde': '50000', 'hasta': null, 'base': '5850', 'porcentaje': '0.25'},
  ],
  'porcentaje_css_decimo': '0.0725',
  'porcentaje_seguro_educativo_decimo': '0',
  'porcentaje_isr_decimo': '0',
  'empresa_nombre': 'Gestio Libre S.A.',
  'empresa_ruc': '',
};

/// API simulada de planilla: cada petición se registra ("POST /api/planillas/7/cerrar") y los cuerpos también.
class RedPlanilla {
  final String rol;
  Map<String, Object?> detalle;
  List<Map<String, Object?>> lista;

  /// Respuestas a medida para las escrituras; si es `null` se usa la respuesta feliz.
  Future<http.Response> Function(http.Request)? alGenerar;
  Future<http.Response> Function(http.Request)? alCerrar;
  Future<http.Response> Function(http.Request)? alAgregarBono;
  Future<http.Response> Function(http.Request)? alGuardarParametros;

  /// Cuántas veces seguidas falla `GET /api/planillas` antes de responder bien.
  int fallasDeLista;

  final registro = <String>[];
  final cuerpos = <String, Map<String, dynamic>>{};

  RedPlanilla({
    this.rol = 'rrhh',
    Map<String, Object?>? detalle,
    List<Map<String, Object?>>? lista,
    this.fallasDeLista = 0,
    this.alGenerar,
    this.alCerrar,
    this.alAgregarBono,
    this.alGuardarParametros,
  }) : detalle = detalle ?? detalleJson(),
       lista = lista ?? [resumenJson()];

  int veces(String peticion) => registro.where((r) => r == peticion).length;

  Future<http.Response> _atender(http.Request peticion) async {
    final ruta = peticion.url.path;
    final clave = '${peticion.method} $ruta';
    registro.add(clave);
    if (peticion.body.isNotEmpty) cuerpos[clave] = jsonDecode(peticion.body) as Map<String, dynamic>;
    switch (clave) {
      case 'GET /api/auth/yo':
        return http.Response(sesionJson(rol), 200, headers: cabecerasJson);
      case 'GET /api/planillas':
        if (fallasDeLista > 0) {
          fallasDeLista--;
          return respuestaJson({'error': 'interno', 'mensaje': 'Falló.'}, 500);
        }
        return respuestaJson(lista);
      case 'GET /api/planillas/7':
        return respuestaJson(detalle);
      case 'POST /api/planillas/quincenas':
        return alGenerar != null ? alGenerar!(peticion) : respuestaJson(detalle, 201);
      case 'POST /api/planillas/7/recalcular':
        return respuestaJson(detalle);
      case 'POST /api/planillas/7/cerrar':
        return alCerrar != null ? alCerrar!(peticion) : respuestaJson(detalleJson(estado: 'cerrada'));
      case 'GET /api/planillas/7/recibos/12':
        return respuestaJson(reciboJson(estado: (detalle['estado'] as String)));
      case 'POST /api/planillas/7/bonos':
        return alAgregarBono != null ? alAgregarBono!(peticion) : respuestaJson(reciboJson(), 201);
      case 'PUT /api/planillas/7/bonos/3':
        return respuestaJson(reciboJson());
      case 'DELETE /api/planillas/7/bonos/3':
        return respuestaJson(reciboJson(bonos: const []));
      case 'GET /api/catalogos/planilla':
        return respuestaJson(configuracionJson());
      case 'PUT /api/catalogos/planilla':
        return alGuardarParametros != null ? alGuardarParametros!(peticion) : respuestaJson(configuracionJson());
    }
    return respuestaJson({'error': 'no_encontrado', 'mensaje': 'No existe.'}, 404);
  }

  MockClient get cliente => MockClient(_atender);
}

/// Abre la pantalla con la red simulada y el tamaño de ventana dado; devuelve el falso de descargas.
Future<GuardarArchivoFalso> abrirPlanilla(
  WidgetTester tester,
  RedPlanilla red, {
  Size tamano = const Size(1280, 900),
}) async {
  tester.view.physicalSize = tamano;
  tester.view.devicePixelRatio = 1;
  addTearDown(tester.view.reset);
  final descargas = GuardarArchivoFalso();
  final contenedor = ProviderContainer(
    overrides: [
      httpClienteProvider.overrideWithValue(red.cliente),
      guardarArchivoProvider.overrideWithValue(descargas),
    ],
  );
  addTearDown(contenedor.dispose);
  await contenedor.read(sesionProvider.future);
  await tester.pumpWidget(
    UncontrolledProviderScope(
      container: contenedor,
      child: const MaterialApp(home: PantallaPlanilla()),
    ),
  );
  await tester.pumpAndSettle();
  return descargas;
}
