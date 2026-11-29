// Patrón Formulario controlado: diálogo para rechazar una solicitud con un motivo obligatorio.
// Muestra dentro el mensaje de la API ante un rechazo del servidor.

import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../api/cliente_api.dart';
import '../tema/tema.dart';
import 'solicitudes_api.dart';

/// Se cierra con `true` si rechazó o si la API no lo permitió por un conflicto de estado (hay que recargar la bandeja).
class DialogoRechazar extends ConsumerStatefulWidget {
  final Solicitud solicitud;

  const DialogoRechazar({super.key, required this.solicitud});

  @override
  ConsumerState<DialogoRechazar> createState() => _EstadoDialogoRechazar();
}

class _EstadoDialogoRechazar extends ConsumerState<DialogoRechazar> {
  static const _maximoDelMotivo = 300;

  final _clave = GlobalKey<FormState>();
  final _motivo = TextEditingController();
  String? _error;
  bool _enviando = false;
  bool _recargarAlCerrar = false;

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
      await ref.read(solicitudesApiProvider).rechazar(widget.solicitud.id, _motivo.text.trim());
      if (mounted) Navigator.of(context).pop(true);
    } on ErrorApi catch (error) {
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
    final solicitud = widget.solicitud;
    return AlertDialog(
      title: const Text('Rechazar solicitud'),
      content: SizedBox(
        width: 420,
        child: Form(
          key: _clave,
          child: SingleChildScrollView(
            child: Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text('${solicitud.solicitante.nombre} · ${etiquetasDeTipoSolicitud[solicitud.tipo] ?? solicitud.tipo}'),
                Text(solicitud.textoDeFechas),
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
            onPressed: _enviando ? null : () => Navigator.of(context).pop(false),
            child: const Text('Cancelar'),
          ),
          FilledButton(
            style: FilledButton.styleFrom(minimumSize: tamanoBotonDialogo),
            onPressed: _enviando ? null : _rechazar,
            child: const Text('Rechazar'),
          ),
        ],
      ],
    );
  }
}
