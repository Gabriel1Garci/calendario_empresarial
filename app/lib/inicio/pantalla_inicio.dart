// Widget de presentación: pantalla de inicio con la fecha, el saludo, el rol y, para quien solicita días, Mi portal.
// Usa el marco común con la barra superior según el rol; el contenido se desplaza si no cabe.
// El botón "Nueva solicitud" va a la derecha del encabezado en pantallas anchas y debajo en las angostas.

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../auth/sesion.dart';
import '../mi_portal/boton_nueva_solicitud.dart';
import '../mi_portal/mi_portal.dart';
import '../navegacion/barra_superior.dart';
import '../tema/tema.dart';
import '../usuarios/roles.dart';
import 'fecha_de_hoy.dart';

/// Ancho máximo del contenido para que en pantallas muy anchas no se estire.
const _anchoMaximo = 1340.0;

/// Desde este ancho el botón se coloca a la derecha del encabezado.
const _anchoParaBotonAlLado = 700.0;

class PantallaInicio extends ConsumerWidget {
  const PantallaInicio({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final usuario = ref.watch(sesionProvider).value;
    // El guardia de navegación garantiza sesión aquí; se protege igual por si hay un parpadeo.
    if (usuario == null) return const Scaffold();
    // Gerencia y Admin no piden días: no ven Mi portal ni el botón.
    final solicita = rolesQueSolicitan.contains(usuario.rol);
    final encabezado = _Encabezado(nombre: usuario.nombre, rol: nombresDeRol[usuario.rol] ?? usuario.rol);
    return MarcoPantalla(
      cuerpo: SingleChildScrollView(
        padding: const EdgeInsets.all(24),
        child: Center(
          child: ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: _anchoMaximo),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                if (solicita)
                  LayoutBuilder(
                    builder: (context, restricciones) => restricciones.maxWidth >= _anchoParaBotonAlLado
                        ? Row(
                            crossAxisAlignment: CrossAxisAlignment.end,
                            children: [
                              Expanded(child: encabezado),
                              const BotonNuevaSolicitud(),
                            ],
                          )
                        : Column(
                            crossAxisAlignment: CrossAxisAlignment.start,
                            children: [encabezado, const SizedBox(height: 16), const BotonNuevaSolicitud()],
                          ),
                  )
                else
                  encabezado,
                if (solicita) ...[const SizedBox(height: 32), MiPortal(rol: usuario.rol)],
              ],
            ),
          ),
        ),
      ),
    );
  }
}

/// Fecha de hoy en Panamá con un punto verde, saludo grande y rol.
class _Encabezado extends StatelessWidget {
  final String nombre;
  final String rol;

  const _Encabezado({required this.nombre, required this.rol});

  @override
  Widget build(BuildContext context) {
    final tema = Theme.of(context);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Row(
          children: [
            Container(
              width: 8,
              height: 8,
              decoration: const BoxDecoration(color: colorSecundario, shape: BoxShape.circle),
            ),
            const SizedBox(width: 8),
            Flexible(
              child: Text(
                encabezadoDeFecha(DateTime.now().toUtc()),
                style: tema.textTheme.labelMedium?.copyWith(letterSpacing: 1),
              ),
            ),
          ],
        ),
        const SizedBox(height: 8),
        Text(
          'Hola, $nombre',
          style: tema.textTheme.displaySmall?.copyWith(fontSize: 36, fontWeight: FontWeight.w800, color: colorPrimario),
        ),
        const SizedBox(height: 4),
        Text(rol, style: tema.textTheme.titleMedium),
      ],
    );
  }
}
