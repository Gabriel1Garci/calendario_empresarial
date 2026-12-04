// Patrón Comando con confirmación: diálogo que resume lo que se va a decidir, avisa del efecto y ejecuta la acción
// que recibe. Muestra dentro el mensaje de la API si falla y no deja enviar dos veces.

import 'package:material_ui/material_ui.dart';

import '../api/cliente_api.dart';
import 'dialogo_protegido.dart';
import 'tema.dart';

/// Se cierra con `true` si decidió o si la API no lo permitió (la bandeja ya cambió: hay que recargarla).
class DialogoDecision extends StatefulWidget {
  final String titulo;

  /// Resumen del registro, una línea por elemento.
  final List<String> lineas;

  /// Efecto de la decisión, en un recuadro destacado.
  final String? efecto;
  final String textoConfirmar;

  /// Llama a la API; si lanza `ErrorApi` se muestra su mensaje.
  final Future<void> Function() accion;

  const DialogoDecision({
    super.key,
    required this.titulo,
    required this.lineas,
    required this.textoConfirmar,
    required this.accion,
    this.efecto,
  });

  @override
  State<DialogoDecision> createState() => _EstadoDialogoDecision();
}

class _EstadoDialogoDecision extends State<DialogoDecision> {
  String? _error;
  bool _enviando = false;

  /// Tras un error de la API el registro ya no está como lo mostraba la bandeja: al cerrar se pide recargarla.
  bool _recargarAlCerrar = false;

  Future<void> _confirmar() async {
    if (_enviando) return;
    setState(() {
      _enviando = true;
      _error = null;
    });
    try {
      await widget.accion();
      if (mounted) Navigator.of(context).pop(true);
    } on ErrorApi catch (error) {
      _recargarAlCerrar = true;
      if (mounted) setState(() => _error = error.mensaje);
    } catch (_) {
      if (mounted) setState(() => _error = mensajeSinConexion);
    } finally {
      if (mounted) setState(() => _enviando = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final colores = Theme.of(context).colorScheme;
    return DialogoProtegido(
      enviando: _enviando,
      recargarAlCerrar: _recargarAlCerrar,
      child: AlertDialog(
        title: Text(widget.titulo),
        content: SizedBox(
          width: 420,
          child: SingleChildScrollView(
            child: Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                for (final linea in widget.lineas) Text(linea),
                if (widget.efecto != null)
                  Container(
                    width: double.infinity,
                    margin: const EdgeInsets.only(top: 12),
                    padding: const EdgeInsets.all(12),
                    color: colores.tertiaryContainer,
                    child: Text(widget.efecto!, style: TextStyle(color: colores.onTertiaryContainer)),
                  ),
                if (_error != null)
                  Padding(
                    padding: const EdgeInsets.only(top: 12),
                    child: Text(_error!, style: TextStyle(color: colores.error)),
                  ),
              ],
            ),
          ),
        ),
        actions: [
          if (_recargarAlCerrar)
            TextButton(onPressed: () => Navigator.of(context).pop(true), child: const Text('Cerrar'))
          else ...[
            TextButton(
              onPressed: _enviando ? null : () => Navigator.of(context).pop(false),
              child: const Text('Cancelar'),
            ),
            FilledButton(
              style: FilledButton.styleFrom(minimumSize: tamanoBotonDialogo),
              onPressed: _enviando ? null : _confirmar,
              child: Text(widget.textoConfirmar),
            ),
          ],
        ],
      ),
    );
  }
}
