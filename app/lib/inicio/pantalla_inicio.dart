// Widget de presentación: pantalla de inicio con el saludo y el rol del usuario.
// Usa el marco común con la barra superior según el rol.

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../auth/sesion.dart';
import '../navegacion/barra_superior.dart';
import '../usuarios/roles.dart';

class PantallaInicio extends ConsumerWidget {
  const PantallaInicio({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final usuario = ref.watch(sesionProvider).value;
    final tema = Theme.of(context);
    // El guardia de navegación garantiza sesión aquí; se protege igual por si hay un parpadeo.
    if (usuario == null) return const Scaffold();
    return MarcoPantalla(
      cuerpo: Center(
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            Text('Hola, ${usuario.nombre}', style: tema.textTheme.headlineMedium),
            const SizedBox(height: 8),
            Text(nombresDeRol[usuario.rol] ?? usuario.rol, style: tema.textTheme.titleMedium),
          ],
        ),
      ),
    );
  }
}
