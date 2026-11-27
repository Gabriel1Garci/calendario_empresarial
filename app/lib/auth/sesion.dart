// Patrón Estado observable (Riverpod) + inyección de dependencias: `sesionProvider`
// guarda quién ha iniciado sesión y avisa a la interfaz cuando cambia;
// `clienteApiProvider` es el punto único donde se crea (o se sustituye en pruebas) el cliente HTTP.

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:http/http.dart' as http;

import '../api/cliente_api.dart';

/// Usuario autenticado, tal como lo devuelve la API (solo los campos que la app usa).
class UsuarioSesion {
  final int id;
  final String nombre;
  final String apellido;
  final String correo;
  final String rol;
  final bool debeCambiarContrasena;

  const UsuarioSesion({
    required this.id,
    required this.nombre,
    required this.apellido,
    required this.correo,
    required this.rol,
    required this.debeCambiarContrasena,
  });

  factory UsuarioSesion.fromJson(Map<String, dynamic> json) => UsuarioSesion(
        id: json['id'] as int,
        nombre: json['nombre'] as String,
        apellido: json['apellido'] as String,
        correo: json['correo'] as String,
        rol: json['rol'] as String,
        debeCambiarContrasena: json['debe_cambiar_contrasena'] as bool,
      );
}

/// Cliente HTTP de bajo nivel. Existe aparte para que una prueba pueda simular la red
/// y aun así usar el `ClienteApi` real, con su cableado del 401 hacia la sesión.
final httpClienteProvider = Provider<http.Client>((ref) => http.Client());

/// Cliente HTTP compartido. Si la API dice 401, la sesión se borra y el guardia
/// de navegación manda al login. Las pruebas lo reemplazan con un cliente simulado.
final clienteApiProvider = Provider<ClienteApi>((ref) {
  return ClienteApi(
    cliente: ref.watch(httpClienteProvider),
    alNoAutenticado: () => ref.read(sesionProvider.notifier).sesionVencida(),
  );
});

/// Estado de la sesión: `null` significa que no hay nadie con sesión iniciada.
final sesionProvider = AsyncNotifierProvider<SesionNotifier, UsuarioSesion?>(
  SesionNotifier.new,
  // Sin reintentos automáticos: si falla la red, se muestra el login y no se repite en silencio.
  retry: (_, _) => null,
);

class SesionNotifier extends AsyncNotifier<UsuarioSesion?> {
  ClienteApi get _api => ref.read(clienteApiProvider);

  /// Al arrancar la app pregunta a la API si la cookie guardada sigue siendo válida.
  @override
  Future<UsuarioSesion?> build() async {
    try {
      return _leerUsuario(await _api.get('/auth/yo'));
    } on ErrorApi catch (error) {
      if (error.estado == 401) return null;
      rethrow;
    }
  }

  /// Si falla lanza `ErrorApi` y la pantalla muestra su mensaje; la sesión no cambia.
  Future<void> iniciar(String correo, String contrasena) async {
    final json = await _api.post('/auth/login', {'correo': correo, 'contrasena': contrasena});
    state = AsyncData(_leerUsuario(json));
  }

  Future<void> cerrar() async {
    await _api.post('/auth/logout');
    state = const AsyncData(null);
  }

  /// Tras cambiar la contraseña se vuelve a pedir el usuario para que `debeCambiarContrasena` quede en falso.
  Future<void> cambiarContrasena(String actual, String nueva) async {
    await _api.post('/auth/cambiar-contrasena', {'actual': actual, 'nueva': nueva});
    state = AsyncData(_leerUsuario(await _api.get('/auth/yo')));
  }

  /// La API respondió 401: la sesión ya no vale. Mientras `build` carga no se toca,
  /// porque ese mismo 401 ya lo resuelve `build` devolviendo `null`.
  void sesionVencida() {
    if (state.isLoading) return;
    state = const AsyncData(null);
  }

  UsuarioSesion _leerUsuario(dynamic json) => UsuarioSesion.fromJson(json as Map<String, dynamic>);
}
