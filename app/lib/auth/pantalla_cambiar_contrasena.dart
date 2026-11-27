// Widget de presentación: cambio de contraseña obligatorio en el primer ingreso.
// Valida localmente que las dos contraseñas nuevas coincidan antes de llamar a la API.

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../api/cliente_api.dart';
import '../tema/logo_gestio.dart';
import 'cerrar_sesion.dart';
import 'sesion.dart';

class PantallaCambiarContrasena extends ConsumerStatefulWidget {
  const PantallaCambiarContrasena({super.key});

  @override
  ConsumerState<PantallaCambiarContrasena> createState() => _EstadoPantallaCambiarContrasena();
}

class _EstadoPantallaCambiarContrasena extends ConsumerState<PantallaCambiarContrasena> {
  final _controladorActual = TextEditingController();
  final _controladorNueva = TextEditingController();
  final _controladorRepetida = TextEditingController();
  String? _mensajeError;
  bool _enviando = false;

  @override
  void dispose() {
    _controladorActual.dispose();
    _controladorNueva.dispose();
    _controladorRepetida.dispose();
    super.dispose();
  }

  Future<void> _cambiarContrasena() async {
    if (_controladorNueva.text != _controladorRepetida.text) {
      setState(() => _mensajeError = 'Las contraseñas no coinciden.');
      return;
    }
    setState(() {
      _enviando = true;
      _mensajeError = null;
    });
    try {
      await ref.read(sesionProvider.notifier).cambiarContrasena(
            _controladorActual.text,
            _controladorNueva.text,
          );
    } on ErrorApi catch (error) {
      if (mounted) setState(() => _mensajeError = error.mensaje);
    } catch (_) {
      // Red caída, API apagada, respuesta ilegible: cualquier otro fallo se muestra igual.
      if (mounted) setState(() => _mensajeError = mensajeSinConexion);
    } finally {
      if (mounted) setState(() => _enviando = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final tema = Theme.of(context);
    return Scaffold(
      body: Center(
        child: SingleChildScrollView(
          child: ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: 420),
            child: Card(
              margin: const EdgeInsets.all(16),
              child: Padding(
                padding: const EdgeInsets.all(24),
                child: Column(
                  mainAxisSize: MainAxisSize.min,
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    const LogoGestio(),
                    const SizedBox(height: 16),
                    Text(
                      'Cambia tu contraseña',
                      textAlign: TextAlign.center,
                      style: tema.textTheme.headlineSmall?.copyWith(
                        color: tema.colorScheme.primary,
                        fontWeight: FontWeight.w700,
                      ),
                    ),
                    const SizedBox(height: 24),
                    TextField(
                      controller: _controladorActual,
                      obscureText: true,
                      decoration: const InputDecoration(labelText: 'Contraseña actual'),
                    ),
                    const SizedBox(height: 16),
                    TextField(
                      controller: _controladorNueva,
                      obscureText: true,
                      decoration: const InputDecoration(
                        labelText: 'Nueva contraseña',
                        helperText: 'Mínimo 10 caracteres.',
                      ),
                    ),
                    const SizedBox(height: 16),
                    TextField(
                      controller: _controladorRepetida,
                      obscureText: true,
                      decoration: const InputDecoration(labelText: 'Repite la nueva contraseña'),
                      onSubmitted: (_) => _enviando ? null : _cambiarContrasena(),
                    ),
                    if (_mensajeError != null) ...[
                      const SizedBox(height: 16),
                      Text(_mensajeError!, style: TextStyle(color: tema.colorScheme.error)),
                    ],
                    const SizedBox(height: 24),
                    FilledButton(
                      onPressed: _enviando ? null : _cambiarContrasena,
                      child: const Text('Cambiar contraseña'),
                    ),
                    const SizedBox(height: 8),
                    // La API permite salir mientras el cambio está pendiente.
                    TextButton(
                      onPressed: _enviando ? null : () => cerrarSesionAvisandoErrores(context, ref),
                      child: const Text('Cerrar sesión'),
                    ),
                  ],
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}
