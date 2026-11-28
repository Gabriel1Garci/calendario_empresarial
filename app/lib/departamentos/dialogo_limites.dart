// Patrón Formulario controlado: diálogo para cambiar los cupos de ausencia (por día y por hora)
// de un departamento. Muestra dentro el mensaje de la API ante un rechazo.

import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../api/cliente_api.dart';
import '../tema/tema.dart';
import 'departamentos_api.dart';

/// Se cierra con `true` si guardó los límites.
class DialogoLimites extends ConsumerStatefulWidget {
  final Departamento departamento;

  const DialogoLimites({super.key, required this.departamento});

  @override
  ConsumerState<DialogoLimites> createState() => _EstadoDialogoLimites();
}

class _EstadoDialogoLimites extends ConsumerState<DialogoLimites> {
  final _clave = GlobalKey<FormState>();
  late final _porDia = TextEditingController(text: '${widget.departamento.limitePorDia}');
  late final _porHora = TextEditingController(text: '${widget.departamento.limitePorHora}');
  String? _error;
  bool _enviando = false;

  @override
  void dispose() {
    _porDia.dispose();
    _porHora.dispose();
    super.dispose();
  }

  String? _numeroObligatorio(String? valor) => int.tryParse(valor?.trim() ?? '') == null ? 'Escribe un número' : null;

  Future<void> _guardar() async {
    if (!_clave.currentState!.validate()) return;
    setState(() {
      _enviando = true;
      _error = null;
    });
    try {
      await ref
          .read(departamentosApiProvider)
          .cambiarLimites(widget.departamento.id, int.parse(_porDia.text.trim()), int.parse(_porHora.text.trim()));
      if (mounted) Navigator.of(context).pop(true);
    } on ErrorApi catch (error) {
      if (mounted) setState(() => _error = error.mensaje);
    } catch (_) {
      if (mounted) setState(() => _error = mensajeSinConexion);
    } finally {
      if (mounted) setState(() => _enviando = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    return AlertDialog(
      title: Text('Límites de ${widget.departamento.nombre}'),
      content: SizedBox(
        width: 420,
        child: Form(
          key: _clave,
          child: SingleChildScrollView(
            child: Column(
              mainAxisSize: MainAxisSize.min,
              children: [
                TextFormField(
                  controller: _porDia,
                  keyboardType: TextInputType.number,
                  inputFormatters: [FilteringTextInputFormatter.digitsOnly],
                  decoration: const InputDecoration(labelText: 'Límite por día'),
                  validator: _numeroObligatorio,
                ),
                TextFormField(
                  controller: _porHora,
                  keyboardType: TextInputType.number,
                  inputFormatters: [FilteringTextInputFormatter.digitsOnly],
                  decoration: const InputDecoration(labelText: 'Límite por hora'),
                  validator: _numeroObligatorio,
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
        TextButton(onPressed: _enviando ? null : () => Navigator.of(context).pop(false), child: const Text('Cancelar')),
        FilledButton(
          style: FilledButton.styleFrom(minimumSize: tamanoBotonDialogo),
          onPressed: _enviando ? null : _guardar,
          child: const Text('Guardar'),
        ),
      ],
    );
  }
}
