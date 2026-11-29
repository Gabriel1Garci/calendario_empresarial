// Widget de presentación: pantalla de inicio con el saludo, el rol y, para quien solicita días, Mi portal.
// Usa el marco común con la barra superior según el rol; el contenido se desplaza si no cabe.

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../auth/sesion.dart';
import '../mi_portal/mi_portal.dart';
import '../navegacion/barra_superior.dart';
import '../usuarios/roles.dart';

/// Ancho máximo del contenido para que en pantallas anchas no se estire.
const _anchoMaximo = 900.0;

class PantallaInicio extends ConsumerWidget {
  const PantallaInicio({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final usuario = ref.watch(sesionProvider).value;
    final tema = Theme.of(context);
    // El guardia de navegación garantiza sesión aquí; se protege igual por si hay un parpadeo.
    if (usuario == null) return const Scaffold();
    return MarcoPantalla(
      cuerpo: SingleChildScrollView(
        padding: const EdgeInsets.all(16),
        child: Center(
          child: ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: _anchoMaximo),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text('Hola, ${usuario.nombre}', style: tema.textTheme.headlineMedium),
                const SizedBox(height: 8),
                Text(nombresDeRol[usuario.rol] ?? usuario.rol, style: tema.textTheme.titleMedium),
                // Gerencia y Admin no piden días: no ven Mi portal ni se les pide el saldo.
                if (rolesQueSolicitan.contains(usuario.rol)) ...[
                  const SizedBox(height: 24),
                  MiPortal(rol: usuario.rol),
                ],
              ],
            ),
          ),
        ),
      ),
    );
  }
}
