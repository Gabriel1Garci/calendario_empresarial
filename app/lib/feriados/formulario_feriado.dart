// Patrón Formulario controlado: diálogo para agregar un feriado o editarlo (fecha, nombre y, al editar, si está activo).
// Muestra dentro el mensaje de la API ante un rechazo (por ejemplo, fecha repetida).

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../api/cliente_api.dart';
import '../tema/tema.dart';
import 'feriados_api.dart';

/// Alta (`feriado == null`) o edición. Se cierra con `true` si guardó algo.
class FormularioFeriado extends ConsumerStatefulWidget {
  final Feriado? feriado;

  /// Año que muestra la pantalla; el selector de fecha de un feriado nuevo abre en enero de ese año.
  final int anio;

  const FormularioFeriado({super.key, this.feriado, required this.anio});

  @override
  ConsumerState<FormularioFeriado> createState() => _EstadoFormularioFeriado();
}

class _EstadoFormularioFeriado extends ConsumerState<FormularioFeriado> {
  final _clave = GlobalKey<FormState>();
  late final _nombre = TextEditingController(text: widget.feriado?.nombre);
  late final _textoFecha = TextEditingController(
    text: widget.feriado == null ? '' : fechaParaPersonas(widget.feriado!.fecha),
  );
  late DateTime? _fecha = widget.feriado?.fecha;
  late bool _activo = widget.feriado?.activo ?? true;
  String? _error;
  bool _enviando = false;

  bool get _esEdicion => widget.feriado != null;

  @override
  void dispose() {
    _nombre.dispose();
    _textoFecha.dispose();
    super.dispose();
  }

  Future<void> _elegirFecha() async {
    final elegida = await showDatePicker(
      context: context,
      initialDate: _fecha ?? DateTime(widget.anio, 1, 1),
      firstDate: DateTime(2000),
      lastDate: DateTime(2100),
    );
    if (elegida == null) return;
    setState(() {
      _fecha = elegida;
      _textoFecha.text = fechaParaPersonas(elegida);
    });
  }

  Future<void> _guardar() async {
    if (!_clave.currentState!.validate()) return;
    setState(() {
      _enviando = true;
      _error = null;
    });
    try {
      final api = ref.read(feriadosApiProvider);
      final nombre = _nombre.text.trim();
      if (_esEdicion) {
        await api.editar(widget.feriado!.id, fecha: _fecha!, nombre: nombre, activo: _activo);
      } else {
        await api.crear(_fecha!, nombre);
      }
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
      title: Text(_esEdicion ? 'Editar feriado' : 'Agregar feriado'),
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
                TextFormField(
                  controller: _textoFecha,
                  readOnly: true,
                  onTap: _elegirFecha,
                  decoration: const InputDecoration(labelText: 'Fecha', suffixIcon: Icon(Icons.calendar_today)),
                  validator: (_) => _fecha == null ? 'Elige una fecha' : null,
                ),
                if (_esEdicion)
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
