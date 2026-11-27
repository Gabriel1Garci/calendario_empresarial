// Acción compartida de interfaz: cerrar sesión avisando con un SnackBar si algo falla.
// La usan la barra superior y la pantalla de cambio de contraseña obligatorio.

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../api/cliente_api.dart';
import 'sesion.dart';

/// Cierra la sesión. Si la API responde con error o no hay red, muestra el motivo y la sesión sigue como estaba.
Future<void> cerrarSesionAvisandoErrores(BuildContext context, WidgetRef ref) async {
  final mensajero = ScaffoldMessenger.of(context);
  try {
    await ref.read(sesionProvider.notifier).cerrar();
  } on ErrorApi catch (error) {
    mensajero.showSnackBar(SnackBar(content: Text(error.mensaje)));
  } catch (_) {
    mensajero.showSnackBar(const SnackBar(content: Text(mensajeSinConexion)));
  }
}
