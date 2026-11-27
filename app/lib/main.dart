// Punto de entrada: arranca Riverpod y monta la aplicación con el tema y el enrutador.
// Patrón Inyección de dependencias: `ProviderScope` es el contenedor; las pruebas lo
// reemplazan pasando `overrides`.

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import 'navegacion/rutas.dart';
import 'tema/tema.dart';

void main() {
  runApp(const ProviderScope(child: AplicacionGestio()));
}

class AplicacionGestio extends ConsumerWidget {
  const AplicacionGestio({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    return MaterialApp.router(
      title: 'Gestio Libre',
      theme: temaGestio(),
      routerConfig: ref.watch(rutasProvider),
    );
  }
}
