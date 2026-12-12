// Punto de entrada: arranca Riverpod y monta la aplicación con el tema y el enrutador.
// Patrón Inyección de dependencias: `ProviderScope` es el contenedor; las pruebas lo
// reemplazan pasando `overrides`.

import 'package:flutter/foundation.dart' show kIsWeb;
import 'package:flutter/semantics.dart' show SemanticsBinding;
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import 'empresa/nombre_empresa.dart';
import 'navegacion/rutas.dart';
import 'tema/tema.dart';

void main() {
  WidgetsFlutterBinding.ensureInitialized();
  // Flutter web pinta en un canvas y por defecto no publica el árbol de accesibilidad.
  // Se activa desde el inicio porque lo necesitan los lectores de pantalla (accesibilidad)
  // y las pruebas de punta a punta (QA/), que localizan botones y campos por su rol y etiqueta.
  if (kIsWeb) SemanticsBinding.instance.ensureSemantics();
  runApp(const ProviderScope(child: AplicacionGestio()));
}

class AplicacionGestio extends ConsumerWidget {
  const AplicacionGestio({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final nombreEmpresa = ref.watch(nombreEmpresaProvider).value ?? nombreEmpresaDeRespaldo;
    return MaterialApp.router(title: nombreEmpresa, theme: temaGestio(), routerConfig: ref.watch(rutasProvider));
  }
}
