// Patrón Guardia de navegación: antes de mostrar cualquier ruta, `redirect` mira la
// sesión y decide si se queda o se manda a otra pantalla (login, cambio de contraseña, inicio).

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

import '../auth/pantalla_cambiar_contrasena.dart';
import '../auth/pantalla_login.dart';
import '../auth/sesion.dart';
import '../inicio/pantalla_inicio.dart';

const _rutaCargando = '/cargando';
const _rutaLogin = '/login';
const _rutaCambiarContrasena = '/cambiar-contrasena';
const _rutaInicio = '/';
const _rutaUsuarios = '/usuarios';

/// El enrutador vive en un provider para crearse una sola vez y poder leerlo desde la app y las pruebas.
final rutasProvider = Provider<GoRouter>(crearRutas);

GoRouter crearRutas(Ref ref) {
  // GoRouter solo vuelve a evaluar `redirect` cuando navega o cuando este notificador avisa.
  // Se avisa cada vez que cambia la sesión (login, logout, 401, cambio de contraseña).
  final sesionCambio = ValueNotifier<int>(0);
  ref.listen(sesionProvider, (_, _) => sesionCambio.value++);

  final enrutador = GoRouter(
    initialLocation: _rutaInicio,
    refreshListenable: sesionCambio,
    redirect: (contexto, estado) => _decidirRedireccion(ref.read(sesionProvider), estado.matchedLocation),
    routes: [
      GoRoute(path: _rutaCargando, builder: (_, _) => const _PantallaCargando()),
      GoRoute(path: _rutaLogin, builder: (_, _) => const PantallaLogin()),
      GoRoute(path: _rutaCambiarContrasena, builder: (_, _) => const PantallaCambiarContrasena()),
      GoRoute(path: _rutaInicio, builder: (_, _) => const PantallaInicio()),
      // Provisional: la Tarea 8 lo reemplaza por la pantalla real de usuarios.
      GoRoute(path: _rutaUsuarios, builder: (_, _) => const _PantallaUsuariosProvisional()),
    ],
  );
  ref.onDispose(() {
    enrutador.dispose();
    sesionCambio.dispose();
  });
  return enrutador;
}

/// Devuelve la ruta a la que hay que ir, o `null` si la ruta actual es válida para esta sesión.
String? _decidirRedireccion(AsyncValue<UsuarioSesion?> sesion, String ruta) {
  // Mientras se pregunta a la API si hay sesión, no se puede decidir: pantalla de espera.
  if (sesion.isLoading && !sesion.hasValue) {
    return ruta == _rutaCargando ? null : _rutaCargando;
  }

  final usuario = sesion.value;
  if (usuario == null) {
    return ruta == _rutaLogin ? null : _rutaLogin;
  }
  if (usuario.debeCambiarContrasena) {
    return ruta == _rutaCambiarContrasena ? null : _rutaCambiarContrasena;
  }
  if (ruta == _rutaLogin || ruta == _rutaCambiarContrasena || ruta == _rutaCargando) {
    return _rutaInicio;
  }
  if (ruta == _rutaUsuarios && usuario.rol != 'admin') {
    return _rutaInicio;
  }
  return null;
}

/// Widget de presentación: espera mientras se consulta la sesión.
class _PantallaCargando extends StatelessWidget {
  const _PantallaCargando();

  @override
  Widget build(BuildContext context) =>
      const Scaffold(body: Center(child: CircularProgressIndicator()));
}

/// Widget de presentación provisional, protegido por rol admin en `_decidirRedireccion`.
class _PantallaUsuariosProvisional extends StatelessWidget {
  const _PantallaUsuariosProvisional();

  @override
  Widget build(BuildContext context) =>
      const Scaffold(body: Center(child: Text('Usuarios')));
}
