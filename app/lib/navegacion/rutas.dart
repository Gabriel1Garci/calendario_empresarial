// Patrón Guardia de navegación: antes de mostrar cualquier ruta, `redirect` mira la
// sesión y decide si se queda o se manda a otra pantalla (login, cambio de contraseña, inicio).

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

import '../auth/pantalla_cambiar_contrasena.dart';
import '../auth/pantalla_login.dart';
import '../auditoria/pantalla_auditoria.dart';
import '../auth/sesion.dart';
import '../calendario/pantalla_calendario.dart';
import '../catalogos/pantalla_catalogos.dart';
import '../departamentos/pantalla_departamentos.dart';
import '../empleados/pantalla_empleados.dart';
import '../feriados/pantalla_feriados.dart';
import '../gerencia/pantalla_panel_gerencia.dart';
import '../horas_extra/pantalla_horas_extra.dart';
import '../incidencias/pantalla_incidencias.dart';
import '../inicio/pantalla_inicio.dart';
import '../planilla/pantalla_planilla.dart';
import '../recibos/pantalla_mis_recibos.dart';
import '../solicitudes/pantalla_aprobaciones.dart';
import '../solicitudes/pantalla_mis_solicitudes.dart';
import '../usuarios/pantalla_usuarios.dart';
import '../usuarios/roles.dart';

const _rutaCargando = '/cargando';
const _rutaLogin = '/login';
const _rutaCambiarContrasena = '/cambiar-contrasena';
const _rutaInicio = '/';
const _rutaUsuarios = '/usuarios';
const _rutaDepartamentos = '/departamentos';
const _rutaFeriados = '/feriados';
const _rutaCatalogos = '/catalogos';
const _rutaEmpleados = '/empleados';
const _rutaSolicitudes = '/solicitudes';
const _rutaAprobaciones = '/aprobaciones';
const _rutaCalendario = '/calendario';
const _rutaIncidencias = '/incidencias';
const _rutaHorasExtra = '/horas-extra';
const _rutaPlanilla = '/planilla';
const _rutaRecibos = '/recibos';
const _rutaGerencia = '/gerencia';
const _rutaAuditoria = '/auditoria';
const _parametroDesde = 'desde';

/// Roles que pueden abrir cada ruta protegida; las rutas que no están aquí las ve cualquier sesión válida.
const rolesPorRuta = {
  _rutaUsuarios: rolesConAccesoAUsuarios,
  _rutaDepartamentos: rolesConAccesoAOrganizacion,
  _rutaFeriados: rolesConAccesoAOrganizacion,
  _rutaCatalogos: rolesConAccesoAOrganizacion,
  _rutaEmpleados: rolesConAccesoAOrganizacion,
  _rutaSolicitudes: rolesQueSolicitan,
  _rutaAprobaciones: rolesQueAprueban,
  _rutaCalendario: rolesConCalendario,
  _rutaIncidencias: rolesQueSolicitan,
  _rutaHorasExtra: rolesQueRegistranHorasExtra,
  _rutaPlanilla: rolesConPlanilla,
  _rutaRecibos: rolesQueSolicitan,
  _rutaGerencia: rolesConPanelGerencia,
  _rutaAuditoria: rolesConAuditoria,
};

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
    redirect: (contexto, estado) => _decidirRedireccion(ref.read(sesionProvider), estado.matchedLocation, estado.uri),
    routes: [
      GoRoute(path: _rutaCargando, builder: (_, _) => const _PantallaCargando()),
      GoRoute(path: _rutaLogin, builder: (_, _) => const PantallaLogin()),
      GoRoute(path: _rutaCambiarContrasena, builder: (_, _) => const PantallaCambiarContrasena()),
      GoRoute(path: _rutaInicio, builder: (_, _) => const PantallaInicio()),
      GoRoute(path: _rutaUsuarios, builder: (_, _) => const PantallaUsuarios()),
      GoRoute(path: _rutaDepartamentos, builder: (_, _) => const PantallaDepartamentos()),
      GoRoute(path: _rutaFeriados, builder: (_, _) => const PantallaFeriados()),
      GoRoute(path: _rutaCatalogos, builder: (_, _) => const PantallaCatalogos()),
      GoRoute(path: _rutaEmpleados, builder: (_, _) => const PantallaEmpleados()),
      GoRoute(path: _rutaSolicitudes, builder: (_, _) => const PantallaMisSolicitudes()),
      GoRoute(path: _rutaAprobaciones, builder: (_, _) => const PantallaAprobaciones()),
      GoRoute(path: _rutaCalendario, builder: (_, _) => const PantallaCalendario()),
      GoRoute(path: _rutaIncidencias, builder: (_, _) => const PantallaIncidencias()),
      GoRoute(path: _rutaHorasExtra, builder: (_, _) => const PantallaHorasExtra()),
      GoRoute(path: _rutaPlanilla, builder: (_, _) => const PantallaPlanilla()),
      GoRoute(path: _rutaRecibos, builder: (_, _) => const PantallaMisRecibos()),
      GoRoute(path: _rutaGerencia, builder: (_, _) => const PantallaPanelGerencia()),
      GoRoute(path: _rutaAuditoria, builder: (_, _) => const PantallaAuditoria()),
    ],
  );
  ref.onDispose(() {
    enrutador.dispose();
    sesionCambio.dispose();
  });
  return enrutador;
}

/// Devuelve la ruta a la que hay que ir, o `null` si la ruta actual es válida para esta sesión.
String? _decidirRedireccion(AsyncValue<UsuarioSesion?> sesion, String ruta, Uri destino) {
  // Mientras se pregunta a la API si hay sesión, no se puede decidir: pantalla de espera.
  if (sesion.isLoading && !sesion.hasValue) {
    if (ruta == _rutaCargando) return null;
    // Se recuerda a dónde iba la persona (p. ej. al refrescar el navegador en /usuarios).
    return '$_rutaCargando?$_parametroDesde=${Uri.encodeComponent(destino.toString())}';
  }

  final usuario = sesion.value;
  if (usuario == null) {
    return ruta == _rutaLogin ? null : _rutaLogin;
  }
  if (usuario.debeCambiarContrasena) {
    return ruta == _rutaCambiarContrasena ? null : _rutaCambiarContrasena;
  }
  if (ruta == _rutaCargando) return _rutaDestinoRecordado(destino);
  if (ruta == _rutaLogin || ruta == _rutaCambiarContrasena) {
    return _rutaInicio;
  }
  final rolesPermitidos = rolesPorRuta[ruta];
  if (rolesPermitidos != null && !rolesPermitidos.contains(usuario.rol)) {
    return _rutaInicio;
  }
  return null;
}

/// Widget de presentación: espera mientras se consulta la sesión.
class _PantallaCargando extends StatelessWidget {
  const _PantallaCargando();

  @override
  Widget build(BuildContext context) => const Scaffold(body: Center(child: CircularProgressIndicator()));
}

/// Ruta guardada en `/cargando?desde=...`. Solo se aceptan rutas internas (`/x`, nunca `//x` ni
/// direcciones externas); al volver a redirigir se aplican de nuevo las reglas de sesión y rol.
String _rutaDestinoRecordado(Uri cargando) {
  final desde = cargando.queryParameters[_parametroDesde];
  if (desde == null || !desde.startsWith('/') || desde.startsWith('//')) return _rutaInicio;
  return desde;
}
