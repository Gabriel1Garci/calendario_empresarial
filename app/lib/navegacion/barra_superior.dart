// Widget de presentación: barra superior con la marca, el menú según el rol y la sesión.
// `MarcoPantalla` la une a un `Scaffold` para que cada pantalla la reutilice con una línea.

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

import '../auth/cerrar_sesion.dart';
import '../auth/sesion.dart';
import '../tema/logo_gestio.dart';
import '../usuarios/roles.dart';

/// Una opción del menú: texto y ruta a la que lleva.
class EntradaMenu {
  final String etiqueta;
  final String ruta;

  const EntradaMenu(this.etiqueta, this.ruta);
}

/// Opciones que ve cada rol. Las rebanadas siguientes agregan aquí sus entradas.
List<EntradaMenu> entradasMenu(String rol) => [
      const EntradaMenu('Inicio', '/'),
      if (rolesConAccesoAUsuarios.contains(rol)) const EntradaMenu('Usuarios', '/usuarios'),
      if (rolesConAccesoAOrganizacion.contains(rol)) ...const [
        EntradaMenu('Departamentos', '/departamentos'),
        EntradaMenu('Feriados', '/feriados'),
        EntradaMenu('Catálogos', '/catalogos'),
      ],
      if (rolesQueSolicitan.contains(rol)) const EntradaMenu('Mis solicitudes', '/solicitudes'),
      if (rolesQueAprueban.contains(rol)) const EntradaMenu('Aprobaciones', '/aprobaciones'),
    ];

/// Por debajo de este ancho el menú pasa a un botón desplegable y se oculta el nombre.
const _anchoMinimoCompleto = 960.0;

class BarraSuperior extends ConsumerWidget implements PreferredSizeWidget {
  const BarraSuperior({super.key});

  @override
  Size get preferredSize => const Size.fromHeight(kToolbarHeight);

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final usuario = ref.watch(sesionProvider).value;
    final entradas = entradasMenu(usuario?.rol ?? '');
    final angosto = MediaQuery.sizeOf(context).width < _anchoMinimoCompleto;
    void cerrarSesion() => cerrarSesionAvisandoErrores(context, ref);

    return AppBar(
      title: Row(
        children: [
          const LogoGestio(altura: 36),
          if (!angosto) ...[
            const SizedBox(width: 8),
            const Text('Gestio Libre'),
            const SizedBox(width: 24),
            // Con muchas entradas (RRHH) el menú se desplaza en horizontal en vez de desbordar la barra.
            Flexible(
              child: SingleChildScrollView(
                scrollDirection: Axis.horizontal,
                child: Row(
                  children: [
                    for (final entrada in entradas)
                      TextButton(onPressed: () => context.go(entrada.ruta), child: Text(entrada.etiqueta)),
                  ],
                ),
              ),
            ),
          ],
        ],
      ),
      actions: [
        if (angosto)
          PopupMenuButton<String>(
            icon: const Icon(Icons.menu),
            tooltip: 'Menú',
            onSelected: context.go,
            itemBuilder: (_) => [
              for (final entrada in entradas) PopupMenuItem(value: entrada.ruta, child: Text(entrada.etiqueta)),
            ],
          )
        else if (usuario != null)
          Padding(padding: const EdgeInsets.symmetric(horizontal: 8), child: Center(child: Text(usuario.nombre))),
        if (angosto)
          IconButton(icon: const Icon(Icons.logout), tooltip: 'Cerrar sesión', onPressed: cerrarSesion)
        else
          TextButton(onPressed: cerrarSesion, child: const Text('Cerrar sesión')),
        const SizedBox(width: 8),
      ],
    );
  }
}

/// Scaffold común de las pantallas internas: barra superior + contenido.
class MarcoPantalla extends StatelessWidget {
  final Widget cuerpo;

  const MarcoPantalla({super.key, required this.cuerpo});

  @override
  Widget build(BuildContext context) => Scaffold(appBar: const BarraSuperior(), body: cuerpo);
}
