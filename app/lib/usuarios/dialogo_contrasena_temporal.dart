// Patrón Formulario controlado (diálogo): pide dos veces la contraseña temporal de otra persona.
// Compara las dos copias en la app (sin llamar a la API) y muestra dentro del diálogo lo que responda la API.

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../api/cliente_api.dart';
import '../tema/tema.dart';
import 'usuarios_api.dart';

/// Diálogo "Contraseña temporal" para `usuario`. Se cierra con `true` si la API la asignó.
class DialogoContrasenaTemporal extends ConsumerStatefulWidget {
  final UsuarioAdmin usuario;

  const DialogoContrasenaTemporal({super.key, required this.usuario});

  @override
  ConsumerState<DialogoContrasenaTemporal> createState() => _EstadoDialogoContrasenaTemporal();
}

class _EstadoDialogoContrasenaTemporal extends ConsumerState<DialogoContrasenaTemporal> {
  final _contrasena = TextEditingController();
  final _repetida = TextEditingController();

  /// Mensaje local o de la API (400/403) que se muestra dentro del diálogo.
  String? _error;
  bool _enviando = false;

  @override
  void dispose() {
    _contrasena.dispose();
    _repetida.dispose();
    super.dispose();
  }

  Future<void> _guardar() async {
    if (_contrasena.text != _repetida.text) {
      setState(() => _error = 'Las contraseñas no coinciden.');
      return;
    }
    setState(() {
      _enviando = true;
      _error = null;
    });
    try {
      await ref.read(usuariosApiProvider).asignarContrasenaTemporal(widget.usuario.id, _contrasena.text);
      if (mounted) Navigator.of(context).pop(true);
    } on ErrorApi catch (error) {
      if (mounted) setState(() => _error = error.mensaje);
    } catch (_) {
      // Red caída, API apagada, respuesta ilegible: se avisa dentro del diálogo.
      if (mounted) setState(() => _error = mensajeSinConexion);
    } finally {
      if (mounted) setState(() => _enviando = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    return AlertDialog(
      title: const Text('Contraseña temporal'),
      content: SizedBox(
        width: 420,
        child: SingleChildScrollView(
          child: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Text('Para ${widget.usuario.nombreCompleto}. Deberá cambiarla al entrar.'),
              TextFormField(
                controller: _contrasena,
                obscureText: true,
                decoration: const InputDecoration(
                  labelText: 'Contraseña temporal',
                  helperText: 'Mínimo 10 caracteres.',
                ),
              ),
              TextFormField(
                controller: _repetida,
                obscureText: true,
                decoration: const InputDecoration(labelText: 'Repite la contraseña'),
                onFieldSubmitted: (_) => _enviando ? null : _guardar(),
              ),
              if (_error != null)
                Padding(
                  padding: const EdgeInsets.only(top: 12),
                  child: Text(_error!, style: TextStyle(color: Theme.of(context).colorScheme.error)),
                ),
            ],
          ),
        ),
      ),
      actions: [
        TextButton(
          onPressed: _enviando ? null : () => Navigator.of(context).pop(false),
          child: const Text('Cancelar'),
        ),
        FilledButton(
          style: FilledButton.styleFrom(minimumSize: tamanoBotonDialogo),
          onPressed: _enviando ? null : _guardar,
          child: const Text('Guardar'),
        ),
      ],
    );
  }
}
