// Patrón Formulario en diálogo: pide concepto y monto de un bono y llama a la API que recibe. Muestra dentro el
// mensaje de la API si lo rechaza. Se cierra devolviendo el `ReciboPlanilla` ya recalculado.

import 'package:material_ui/material_ui.dart';

import '../api/cliente_api.dart';
import '../tema/dialogo_protegido.dart';
import '../tema/tema.dart';
import 'planilla_api.dart';

/// Diálogo para agregar o editar un bono; se cierra con el recibo recalculado.
class DialogoBono extends StatefulWidget {
  final String titulo;
  final String conceptoInicial;
  final String montoInicial;

  /// Llama a la API (agregar o editar); si lanza `ErrorApi` se muestra su mensaje.
  final Future<ReciboPlanilla> Function(String concepto, String monto) guardar;

  const DialogoBono({
    super.key,
    required this.titulo,
    required this.guardar,
    this.conceptoInicial = '',
    this.montoInicial = '',
  });

  @override
  State<DialogoBono> createState() => _EstadoDialogoBono();
}

class _EstadoDialogoBono extends State<DialogoBono> {
  late final _concepto = TextEditingController(text: widget.conceptoInicial);
  late final _monto = TextEditingController(text: widget.montoInicial);
  String? _error;
  bool _enviando = false;

  @override
  void dispose() {
    _concepto.dispose();
    _monto.dispose();
    super.dispose();
  }

  Future<void> _guardar() async {
    if (_enviando) return;
    setState(() {
      _enviando = true;
      _error = null;
    });
    try {
      final recibo = await widget.guardar(_concepto.text.trim(), _monto.text.trim().replaceAll(',', '.'));
      if (mounted) Navigator.of(context).pop(recibo);
    } on ErrorApi catch (error) {
      if (mounted) setState(() => _error = error.mensaje);
    } catch (_) {
      if (mounted) setState(() => _error = mensajeSinConexion);
    } finally {
      if (mounted) setState(() => _enviando = false);
    }
  }

  @override
  Widget build(BuildContext context) => DialogoProtegido(
    enviando: _enviando,
    recargarAlCerrar: false,
    child: AlertDialog(
      title: Text(widget.titulo),
      content: SizedBox(
        width: 420,
        child: SingleChildScrollView(
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              TextField(
                controller: _concepto,
                decoration: const InputDecoration(labelText: 'Concepto'),
              ),
              const SizedBox(height: 12),
              TextField(
                controller: _monto,
                keyboardType: const TextInputType.numberWithOptions(decimal: true),
                decoration: const InputDecoration(labelText: 'Monto', prefixText: 'B/. '),
              ),
              if (_error != null)
                Padding(
                  padding: const EdgeInsets.only(top: 12),
                  child: Align(
                    alignment: Alignment.centerLeft,
                    child: Text(_error!, style: const TextStyle(color: colorError)),
                  ),
                ),
            ],
          ),
        ),
      ),
      actions: [
        TextButton(onPressed: _enviando ? null : () => Navigator.of(context).pop(), child: const Text('Cancelar')),
        FilledButton(
          style: FilledButton.styleFrom(minimumSize: tamanoBotonDialogo),
          onPressed: _enviando ? null : _guardar,
          child: const Text('Guardar'),
        ),
      ],
    ),
  );
}
