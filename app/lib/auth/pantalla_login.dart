// Widget de presentación: formulario de inicio de sesión. No decide a dónde ir después;
// al iniciar, el guardia de navegación (rutas.dart) reacciona al cambio de sesión.

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../api/cliente_api.dart';
import 'sesion.dart';

const _mensajeSinConexion = 'No se pudo conectar con el servidor. Intenta de nuevo.';

class PantallaLogin extends ConsumerStatefulWidget {
  const PantallaLogin({super.key});

  @override
  ConsumerState<PantallaLogin> createState() => _EstadoPantallaLogin();
}

class _EstadoPantallaLogin extends ConsumerState<PantallaLogin> {
  final _controladorCorreo = TextEditingController();
  final _controladorContrasena = TextEditingController();
  String? _mensajeError;
  bool _enviando = false;

  @override
  void dispose() {
    _controladorCorreo.dispose();
    _controladorContrasena.dispose();
    super.dispose();
  }

  Future<void> _iniciarSesion() async {
    setState(() {
      _enviando = true;
      _mensajeError = null;
    });
    try {
      await ref.read(sesionProvider.notifier).iniciar(
            _controladorCorreo.text,
            _controladorContrasena.text,
          );
    } on ErrorApi catch (error) {
      if (mounted) setState(() => _mensajeError = error.mensaje);
    } catch (_) {
      // Red caída, API apagada, respuesta ilegible: cualquier otro fallo se muestra igual.
      if (mounted) setState(() => _mensajeError = _mensajeSinConexion);
    } finally {
      if (mounted) setState(() => _enviando = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final tema = Theme.of(context);
    return Scaffold(
      body: Center(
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
                  Text(
                    'Gestio Libre',
                    textAlign: TextAlign.center,
                    style: tema.textTheme.headlineMedium?.copyWith(
                      color: tema.colorScheme.primary,
                      fontWeight: FontWeight.w700,
                    ),
                  ),
                  const SizedBox(height: 24),
                  TextField(
                    controller: _controladorCorreo,
                    keyboardType: TextInputType.emailAddress,
                    decoration: const InputDecoration(labelText: 'Correo'),
                  ),
                  const SizedBox(height: 16),
                  TextField(
                    controller: _controladorContrasena,
                    obscureText: true,
                    decoration: const InputDecoration(labelText: 'Contraseña'),
                    onSubmitted: (_) => _enviando ? null : _iniciarSesion(),
                  ),
                  if (_mensajeError != null) ...[
                    const SizedBox(height: 16),
                    Text(_mensajeError!, style: TextStyle(color: tema.colorScheme.error)),
                  ],
                  const SizedBox(height: 24),
                  FilledButton(
                    onPressed: _enviando ? null : _iniciarSesion,
                    child: const Text('Iniciar sesión'),
                  ),
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }
}
