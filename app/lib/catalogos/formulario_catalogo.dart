// Patrón Formulario controlado reutilizable: un solo diálogo para agregar o editar un tipo de permiso o un motivo.
// Quien lo abre le pasa, como función, qué hacer al guardar (Patrón Estrategia), así no se repite el formulario.

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../api/cliente_api.dart';
import '../tema/tema.dart';

/// Lo que se hace con los datos del formulario: llamar a la API para crear o para editar.
typedef GuardarCatalogo = Future<void> Function(String nombre, bool conGoce, bool activo);

/// Se cierra con `true` si guardó algo.
class FormularioCatalogo extends ConsumerStatefulWidget {
  final String titulo;
  final String nombreInicial;

  /// `null` si el catálogo no tiene "con goce" (motivos): no se muestra el interruptor.
  final bool? conGoceInicial;

  /// `null` al agregar (siempre queda activo): no se muestra el interruptor "Activo".
  final bool? activoInicial;
  final GuardarCatalogo guardar;

  const FormularioCatalogo({
    super.key,
    required this.titulo,
    this.nombreInicial = '',
    this.conGoceInicial,
    this.activoInicial,
    required this.guardar,
  });

  @override
  ConsumerState<FormularioCatalogo> createState() => _EstadoFormularioCatalogo();
}

class _EstadoFormularioCatalogo extends ConsumerState<FormularioCatalogo> {
  final _clave = GlobalKey<FormState>();
  late final _nombre = TextEditingController(text: widget.nombreInicial);
  late bool _conGoce = widget.conGoceInicial ?? false;
  late bool _activo = widget.activoInicial ?? true;
  String? _error;
  bool _enviando = false;

  @override
  void dispose() {
    _nombre.dispose();
    super.dispose();
  }

  Future<void> _guardar() async {
    if (!_clave.currentState!.validate()) return;
    setState(() {
      _enviando = true;
      _error = null;
    });
    try {
      await widget.guardar(_nombre.text.trim(), _conGoce, _activo);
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
      title: Text(widget.titulo),
      content: SizedBox(
        width: 420,
        child: Form(
          key: _clave,
          child: SingleChildScrollView(
            child: Column(
              mainAxisSize: MainAxisSize.min,
              children: [
                TextFormField(
                  controller: _nombre,
                  decoration: const InputDecoration(labelText: 'Nombre'),
                  validator: (valor) => (valor == null || valor.trim().isEmpty) ? 'Obligatorio' : null,
                ),
                if (widget.conGoceInicial != null)
                  SwitchListTile(
                    contentPadding: EdgeInsets.zero,
                    title: const Text('Con goce por defecto'),
                    value: _conGoce,
                    onChanged: (valor) => setState(() => _conGoce = valor),
                  ),
                if (widget.activoInicial != null)
                  SwitchListTile(
                    contentPadding: EdgeInsets.zero,
                    title: const Text('Activo'),
                    value: _activo,
                    onChanged: (valor) => setState(() => _activo = valor),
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
