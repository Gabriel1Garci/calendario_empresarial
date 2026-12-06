// Pruebas del proveedor del nombre de la empresa: nunca falla; ante cualquier problema devuelve el respaldo.

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';

import 'package:app/auth/sesion.dart';
import 'package:app/empresa/nombre_empresa.dart';

const _cabeceras = {'content-type': 'application/json; charset=utf-8'};

Future<String> _nombreCon(Future<http.Response> Function(http.Request) respuesta) async {
  final contenedor = ProviderContainer(overrides: [httpClienteProvider.overrideWithValue(MockClient(respuesta))]);
  addTearDown(contenedor.dispose);
  return contenedor.read(nombreEmpresaProvider.future);
}

void main() {
  test('da_el_nombre_que_responde_la_api', () async {
    String? ruta;
    final nombre = await _nombreCon((peticion) async {
      ruta = peticion.url.path;
      return http.Response('{"nombre":"Comercial Istmo S.A."}', 200, headers: _cabeceras);
    });

    expect(nombre, 'Comercial Istmo S.A.');
    expect(ruta, '/api/empresa');
  });

  test('nombre_vacio_da_el_respaldo', () async {
    expect(await _nombreCon((_) async => http.Response('{"nombre":"  "}', 200, headers: _cabeceras)), 'Gestio Libre');
  });

  test('error_500_da_el_respaldo', () async {
    expect(await _nombreCon((_) async => http.Response('{}', 500, headers: _cabeceras)), 'Gestio Libre');
  });

  test('respuesta_inesperada_da_el_respaldo', () async {
    expect(await _nombreCon((_) async => http.Response('[]', 200, headers: _cabeceras)), nombreEmpresaDeRespaldo);
  });

  test('fallo_de_red_da_el_respaldo', () async {
    expect(await _nombreCon((_) async => throw http.ClientException('sin red')), 'Gestio Libre');
  });

  test('un_401_da_el_respaldo_y_no_vence_la_sesion', () async {
    const sesion =
        '{"id":1,"nombre":"Ana","apellido":"P","correo":"a@e.com","rol":"rrhh","debe_cambiar_contrasena":false}';
    final contenedor = ProviderContainer(
      overrides: [
        httpClienteProvider.overrideWithValue(
          MockClient((peticion) async {
            if (peticion.url.path == '/api/auth/yo') return http.Response(sesion, 200, headers: _cabeceras);
            return http.Response('{"error":"no_autenticado","mensaje":"x"}', 401, headers: _cabeceras);
          }),
        ),
      ],
    );
    addTearDown(contenedor.dispose);
    await contenedor.read(sesionProvider.future);

    expect(await contenedor.read(nombreEmpresaProvider.future), 'Gestio Libre');
    expect(contenedor.read(sesionProvider).value, isNotNull, reason: 'el pedido de empresa no debe vencer la sesión');
  });
}
