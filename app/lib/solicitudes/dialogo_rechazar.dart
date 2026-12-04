// Patrón Formulario controlado: diálogo para rechazar un registro (solicitud, horas extra...) con un motivo obligatorio.
// Muestra dentro el mensaje de la API ante un rechazo del servidor.

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../api/cliente_api.dart';
import '../tema/dialogo_protegido.dart';
import '../tema/tema.dart';

/// Se cierra con `true` si rechazó o si la API no lo permitió por un conflicto de estado (hay que recargar la bandeja).
class DialogoRechazar extends StatefulWidget {
  final String titulo;

  /// Resumen del registro que se rechaza, una línea por elemento.
  final List<String> lineas;

  /// Llama a la API con el motivo ya recortado; si lanza `ErrorApi` se muestra su mensaje.
  final Future<void> Function(String motivo) alRechazar;

  const DialogoRechazar({super.key, required this.titulo, required this.lineas, required this.alRechazar});

  @override
  State<DialogoRechazar> createState() => _EstadoDialogoRechazar();
}

class _EstadoDialogoRechazar extends State<DialogoRechazar> {
  static const _maximoDelMotivo = 300;

  final _clave = GlobalKey<FormState>();
  final _motivo = TextEditingController();
  String? _error;
  bool _enviando = false;
  bool _recargarAlCerrar = false;

  /// Cualquier error de la API: al cerrar (aunque sea con Esc) se pide recargar la bandeja.
  bool _huboErrorDeApi = false;

  @override
  void dispose() {
    _motivo.dispose();
    super.dispose();
  }

  String? _motivoObligatorio(String? valor) =>
      (valor?.trim().isEmpty ?? true) ? 'Escribe el motivo del rechazo.' : null;

  Future<void> _rechazar() async {
    if (!_clave.currentState!.validate()) return;
    setState(() {
      _enviando = true;
      _error = null;
    });
    try {
      await widget.alRechazar(_motivo.text.trim());
      if (mounted) Navigator.of(context).pop(true);
    } on ErrorApi catch (error) {
      _huboErrorDeApi = true;
      _recargarAlCerrar = error.estado == 409;
      if (mounted) setState(() => _error = error.mensaje);
    } catch (_) {
      if (mounted) setState(() => _error = mensajeSinConexion);
    } finally {
      if (mounted) setState(() => _enviando = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    return DialogoProtegido(
      enviando: _enviando,
      recargarAlCerrar: _huboErrorDeApi,
      child: AlertDialog(
        title: Text(widget.titulo),
        content: SizedBox(
          width: 420,
          child: Form(
            key: _clave,
            child: SingleChildScrollView(
              child: Column(
                mainAxisSize: MainAxisSize.min,
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  for (final linea in widget.lineas) Text(linea),
                  TextFormField(
                    controller: _motivo,
                    maxLines: 3,
                    inputFormatters: [LengthLimitingTextInputFormatter(_maximoDelMotivo)],
                    decoration: const InputDecoration(labelText: 'Motivo'),
                    validator: _motivoObligatorio,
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
        ),
        actions: [
          if (_recargarAlCerrar)
            TextButton(onPressed: () => Navigator.of(context).pop(true), child: const Text('Cerrar'))
          else ...[
            TextButton(
              onPressed: _enviando ? null : () => Navigator.of(context).pop(_huboErrorDeApi),
              child: const Text('Cancelar'),
            ),
            FilledButton(
              style: FilledButton.styleFrom(minimumSize: tamanoBotonDialogo),
              onPressed: _enviando ? null : _rechazar,
              child: const Text('Rechazar'),
            ),
          ],
        ],
      ),
    );
  }
}
