// Patrón Adaptador / cliente HTTP: esconde el paquete `http` detrás de cuatro métodos
// (get, post, put, delete) que hablan JSON con la API y traducen los errores a `ErrorApi`.

import 'dart:convert';

import 'package:http/http.dart' as http;

/// Texto que se muestra cuando la petición ni siquiera llegó a la API (red caída, servidor apagado).
const mensajeSinConexion = 'No se pudo conectar con el servidor. Intenta de nuevo.';

/// Error que devuelve la API: `{"error": "<codigo>", "mensaje": "<texto>"}`.
class ErrorApi implements Exception {
  final int estado;
  final String codigo;
  final String mensaje;

  /// Datos extra que la API agrega a algunos errores (por ejemplo, quiénes faltan en `faltan_datos`); `null` si no hay.
  final Object? detalle;

  const ErrorApi({required this.estado, required this.codigo, required this.mensaje, this.detalle});

  @override
  String toString() => 'ErrorApi($estado, $codigo): $mensaje';
}

class ClienteApi {
  static const _mensajeInesperado = 'Ocurrió un error inesperado. Intenta de nuevo.';

  final http.Client _cliente;
  final String _base;

  /// Se llama cuando la API responde 401 en una ruta distinta de login: la sesión
  /// ya no es válida y quien creó el cliente decide qué hacer (borrar la sesión).
  /// Va como callback para que este archivo no dependa de Riverpod.
  final void Function()? alNoAutenticado;

  ClienteApi({http.Client? cliente, this._base = '/api', this.alNoAutenticado}) : _cliente = cliente ?? http.Client();

  Future<dynamic> get(String ruta) => _enviar('GET', ruta);

  Future<dynamic> post(String ruta, [Object? cuerpo]) => _enviar('POST', ruta, cuerpo);

  Future<dynamic> put(String ruta, Object cuerpo) => _enviar('PUT', ruta, cuerpo);

  Future<dynamic> delete(String ruta) => _enviar('DELETE', ruta);

  Future<dynamic> _enviar(String metodo, String ruta, [Object? cuerpo]) async {
    final peticion = http.Request(metodo, Uri.parse('$_base$ruta'));
    // X-Gestio va siempre: la API lo exige en las escrituras como defensa contra CSRF
    // (un formulario de otro sitio no puede añadir encabezados propios).
    peticion.headers['Content-Type'] = 'application/json';
    peticion.headers['X-Gestio'] = '1';
    if (cuerpo != null) peticion.body = jsonEncode(cuerpo);

    final respuesta = await http.Response.fromStream(await _cliente.send(peticion));

    if (respuesta.statusCode >= 200 && respuesta.statusCode < 300) {
      if (respuesta.body.isEmpty) return null;
      return jsonDecode(utf8.decode(respuesta.bodyBytes));
    }
    // Un 401 fuera de login significa que la cookie venció o fue revocada: se avisa
    // para que la app vuelva al login. En login un 401 solo es "credenciales malas".
    if (respuesta.statusCode == 401 && ruta != '/auth/login') {
      alNoAutenticado?.call();
    }
    throw _leerError(respuesta);
  }

  /// Lee el JSON de error; si el cuerpo no es el esperado usa un error genérico.
  ErrorApi _leerError(http.Response respuesta) {
    try {
      final json = jsonDecode(utf8.decode(respuesta.bodyBytes)) as Map<String, dynamic>;
      return ErrorApi(
        estado: respuesta.statusCode,
        codigo: json['error'] as String,
        mensaje: json['mensaje'] as String,
        detalle: json['detalle'],
      );
    } catch (_) {
      return ErrorApi(estado: respuesta.statusCode, codigo: 'desconocido', mensaje: _mensajeInesperado);
    }
  }
}
