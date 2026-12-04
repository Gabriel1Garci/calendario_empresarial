// Ayudante de pruebas de Recibos y XIII mes: JSON de la API simulada (según el contrato), una red simulada que registra
// las peticiones y la forma de abrir una pantalla con ella. Solo se simula la red; providers y widgets son los reales.

import 'dart:convert';
import 'dart:io';
import 'dart:typed_data';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:material_ui/material_ui.dart';

import 'package:app/auth/sesion.dart';
import 'package:app/descargas/guardar_archivo.dart';
import 'package:app/main.dart';
import 'package:app/planilla/planilla_api.dart';

import '../incidencias/apoyo_incidencias.dart';
import '../planilla/apoyo_planilla.dart';

/// La fuente Plus Jakarta Sans de los assets, como la recibe `pdfDeRecibo`.
ByteData fuenteDePrueba() =>
    ByteData.sublistView(File('assets/fuentes/PlusJakartaSans-Variable.ttf').readAsBytesSync());

Map<String, Object?> _linea(
  String clase,
  String tipo,
  String concepto,
  String monto, {
  String? cantidad,
  String? quincenaOrigen,
  Object? detalle,
  List<Map<String, Object?>> registros = const [],
}) => {
  'clase': clase,
  'tipo': tipo,
  'concepto': concepto,
  'cantidad': cantidad,
  'monto': monto,
  'quincena_origen': quincenaOrigen,
  'detalle': detalle,
  'origenes': {'cantidad_registros': registros.length, 'registros': registros},
};

/// Recibo de una quincena cerrada, con bonos, un ajuste de la quincena anterior y saldo de vacaciones.
Map<String, Object?> reciboCerradoJson() => {
  'planilla': {
    'id': 7,
    'tipo': 'quincena',
    'etiqueta': '1–15 oct 2026',
    'inicio': '2026-10-01',
    'fin': '2026-10-15',
    'estado': 'cerrada',
  },
  'empresa': {'nombre': 'Gestio Libre S.A.', 'ruc': '155-123-4567'},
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
    _linea('salario_ordinario', 'ingreso', 'Salario ordinario', '320.00', cantidad: '11.00'),
    _linea(
      'horas_extra',
      'ingreso',
      'Horas extra',
      '21.25',
      cantidad: '3',
      registros: [
        {'tipo_registro': 'tramo_horas_extra', 'registro_id': 5, 'fecha': '2026-10-05', 'con_efecto': true},
      ],
    ),
    _linea(
      'bonos',
      'ingreso',
      'Bonos',
      '75.00',
      detalle: [
        {'concepto': 'Productividad', 'monto': '50.00'},
        {'concepto': 'Puntualidad', 'monto': '25.00'},
      ],
    ),
    _linea('ajuste', 'ingreso', 'Ajuste de ausencia', '10.00', quincenaOrigen: '16–30 sep 2026'),
    _linea('tardanza', 'descuento', 'Tardanza', '5.00'),
    _linea('css', 'deduccion', 'Seguro social', '42.90'),
    _linea('seguro_educativo', 'deduccion', 'Seguro educativo', '5.50'),
    _linea('isr', 'deduccion', 'Impuesto sobre la renta', '2.54'),
  ],
  'bonos': [
    {'id': 3, 'concepto': 'Productividad', 'monto': '50.00'},
    {'id': 4, 'concepto': 'Puntualidad', 'monto': '25.00'},
  ],
  'total_ingresos': '405.00',
  'total_descuentos': '5.00',
  'base_gravable': '400.00',
  'css': '42.90',
  'seguro_educativo': '5.50',
  'isr': '2.54',
  'neto': '349.06',
  'saldo_vacaciones': '12.5',
  'advertencias': <String>[],
};

/// Recibo del XIII mes de la 3.ª partida: 8 quincenas, las dos primeras estimadas.
Map<String, Object?> reciboDecimoJson({String estado = 'cerrada'}) {
  final quincenas = [
    for (final q in [
      '16–31 ago',
      '1–15 sep',
      '16–30 sep',
      '1–15 oct',
      '16–31 oct',
      '1–15 nov',
      '16–30 nov',
      '1–15 dic',
    ])
      {'quincena': '$q 2026', 'monto': '400.00', 'estimado': q.contains('ago') || q.contains('1–15 sep')},
  ];
  return {
    'planilla': {
      'id': 9,
      'tipo': 'decimo',
      'etiqueta': 'XIII mes – 3.ª partida 2026',
      'inicio': '2026-08-16',
      'fin': '2026-12-15',
      'estado': estado,
    },
    'empresa': {'nombre': 'Gestio Libre S.A.', 'ruc': ''},
    'persona': {
      'nombre_completo': 'Ana Pérez',
      'cedula': '8-123-456',
      'departamento': 'Operaciones',
      'fecha_ingreso': '2024-03-01',
    },
    'salario_mensual': '800.00',
    'tipo_jornada': 'diurna',
    'dias_pagables': '120.00',
    'lineas': [
      _linea('decimo', 'ingreso', 'XIII mes', '266.67', cantidad: '3200.00', detalle: quincenas),
      _linea('css', 'deduccion', 'Seguro social', '19.33'),
      _linea('isr', 'deduccion', 'Impuesto sobre la renta', '0.00'),
    ],
    'bonos': <Object>[],
    'total_ingresos': '266.67',
    'total_descuentos': '0.00',
    'base_gravable': '266.67',
    'css': '19.33',
    'seguro_educativo': '0.00',
    'isr': '0.00',
    'neto': '247.34',
    'saldo_vacaciones': estado == 'cerrada' ? '12.5' : null,
    'advertencias': <String>[],
  };
}

/// Planilla de XIII mes: una persona (Ana) con su fila.
Map<String, Object?> decimoDetalleJson({String estado = 'borrador', List<String> sinCerrar = const []}) => {
  'id': 9,
  'tipo': 'decimo',
  'etiqueta': 'XIII mes – 3.ª partida 2026',
  'inicio': '2026-08-16',
  'fin': '2026-12-15',
  'estado': estado,
  'totales': {'ingresos': '266.67', 'descuentos': '0.00', 'deducciones': '19.33', 'neto': '247.34'},
  'avisos': {
    'sin_salario': <Object>[],
    'sin_departamento': <Object>[],
    'neto_negativo': <Object>[],
    'quincenas_sin_cerrar': sinCerrar,
  },
  'recibos': [
    reciboResumenJson(
      conceptos: const {'decimo': '266.67', 'css': '19.33', 'isr': '0.00'},
      ingresos: '266.67',
      deducciones: '19.33',
      neto: '247.34',
    ),
  ],
};

Map<String, Object?> resumenDecimoJson({String estado = 'borrador'}) => {
  'id': 9,
  'tipo': 'decimo',
  'etiqueta': 'XIII mes – 3.ª partida 2026',
  'inicio': '2026-08-16',
  'fin': '2026-12-15',
  'estado': estado,
};

/// API simulada de recibos y XIII mes; registra "METODO /api/ruta?consulta" y los cuerpos enviados.
class RedRecibos {
  final String rol;
  Map<String, Object?> decimoDetalle;
  List<Map<String, Object?>> decimos;
  List<Map<String, Object?>> mios;
  Map<String, Object?> reciboDecimo;
  Future<http.Response> Function(http.Request)? alGenerarDecimo;

  /// Si es `true`, la lista de quincenas trae la 7 cerrada y su detalle (para abrir el recibo cerrado de Ana).
  final bool quincenaCerrada;

  final registro = <String>[];
  final cuerpos = <String, Map<String, dynamic>>{};

  RedRecibos({
    this.rol = 'rrhh',
    Map<String, Object?>? decimoDetalle,
    List<Map<String, Object?>>? decimos,
    List<Map<String, Object?>>? mios,
    Map<String, Object?>? reciboDecimo,
    this.alGenerarDecimo,
    this.quincenaCerrada = false,
  }) : decimoDetalle = decimoDetalle ?? decimoDetalleJson(),
       decimos = decimos ?? [resumenDecimoJson()],
       mios = mios ?? [miReciboJson()],
       reciboDecimo = reciboDecimo ?? reciboDecimoJson();

  int veces(String peticion) => registro.where((r) => r == peticion).length;

  Future<http.Response> _atender(http.Request peticion) async {
    final clave = '${peticion.method} ${peticion.url.path}';
    registro.add(peticion.url.query.isEmpty ? clave : '$clave?${peticion.url.query}');
    if (peticion.body.isNotEmpty) cuerpos[clave] = jsonDecode(peticion.body) as Map<String, dynamic>;
    switch (clave) {
      case 'GET /api/auth/yo':
        return http.Response(sesionJson(rol), 200, headers: cabecerasJson);
      case 'GET /api/planillas':
        if (peticion.url.queryParameters['tipo'] == 'decimo') return respuestaJson(decimos);
        return respuestaJson(quincenaCerrada ? [resumenJson(estado: 'cerrada')] : <Object>[]);
      case 'GET /api/planillas/7':
        return respuestaJson(detalleJson(estado: 'cerrada'));
      case 'GET /api/planillas/9':
        return respuestaJson(decimoDetalle);
      case 'POST /api/planillas/decimo':
        return alGenerarDecimo != null ? alGenerarDecimo!(peticion) : respuestaJson(decimoDetalle, 201);
      case 'POST /api/planillas/9/recalcular':
        return respuestaJson(decimoDetalle);
      case 'POST /api/planillas/9/cerrar':
        return respuestaJson(decimoDetalleJson(estado: 'cerrada'));
      case 'GET /api/planillas/9/recibos/12':
        return respuestaJson(reciboDecimo);
      case 'GET /api/planillas/7/recibos/12':
        return respuestaJson(reciboCerradoJson());
      case 'GET /api/recibos/mios':
        return rol == 'gerencia' || rol == 'admin'
            ? respuestaJson({'error': 'prohibido', 'mensaje': 'No permitido.'}, 403)
            : respuestaJson(mios);
      case 'GET /api/recibos/7':
        return respuestaJson(reciboCerradoJson());
      case 'GET /api/recibos/9':
        return respuestaJson(reciboDecimo);
    }
    return respuestaJson({'error': 'no_encontrado', 'mensaje': 'No existe.'}, 404);
  }

  MockClient get cliente => MockClient(_atender);
}

/// Un elemento de `GET /api/recibos/mios`.
Map<String, Object?> miReciboJson({int id = 7, Map<String, Object?>? planilla, String neto = '349.06'}) => {
  'id': id,
  'planilla': planilla ?? {...resumenJson(estado: 'cerrada')},
  'neto': neto,
  'cerrada_en': '2026-10-16T10:00:00Z',
};

/// Abre la aplicación completa con la red y las descargas simuladas, ya con sesión.
Future<({ProviderContainer contenedor, GuardarArchivoFalso descargas})> abrirAplicacion(
  WidgetTester tester,
  RedRecibos red, {
  Size tamano = const Size(1280, 900),
}) async {
  tester.view.physicalSize = tamano;
  tester.view.devicePixelRatio = 1;
  tester.platformDispatcher.textScaleFactorTestValue = 0.5;
  addTearDown(tester.view.reset);
  addTearDown(tester.platformDispatcher.clearTextScaleFactorTestValue);
  final descargas = GuardarArchivoFalso();
  await tester.pumpWidget(
    ProviderScope(
      overrides: [
        httpClienteProvider.overrideWithValue(red.cliente),
        guardarArchivoProvider.overrideWithValue(descargas),
      ],
      child: const AplicacionGestio(),
    ),
  );
  await tester.pumpAndSettle();
  return (contenedor: ProviderScope.containerOf(tester.element(find.byType(AplicacionGestio))), descargas: descargas);
}

/// Abre el recibo de ejemplo ya parseado.
ReciboPlanilla reciboDe(Map<String, Object?> json) => ReciboPlanilla.fromJson(json);
