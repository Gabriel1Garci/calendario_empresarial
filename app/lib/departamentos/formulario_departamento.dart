// Patrón Formulario controlado: diálogo para crear un departamento (solo nombre) o editarlo
// (nombre y supervisor). Muestra dentro el mensaje de la API ante un rechazo.

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../api/cliente_api.dart';
import '../tema/tema.dart';
import 'departamentos_api.dart';

/// Alta (`departamento == null`) o edición. Se cierra con `true` si guardó algo.
class FormularioDepartamento extends ConsumerStatefulWidget {
  final Departamento? departamento;

  const FormularioDepartamento({super.key, this.departamento});

  @override
  ConsumerState<FormularioDepartamento> createState() => _EstadoFormularioDepartamento();
}

class _EstadoFormularioDepartamento extends ConsumerState<FormularioDepartamento> {
  final _clave = GlobalKey<FormState>();
  late final _nombre = TextEditingController(text: widget.departamento?.nombre);
  late int? _supervisorId = widget.departamento?.supervisor?.id;

  /// Personas que pueden supervisar este departamento; `null` mientras se cargan.
  List<SupervisorResumen>? _candidatos;
  String? _error;
  bool _enviando = false;

  bool get _esEdicion => widget.departamento != null;

  @override
  void initState() {
    super.initState();
    if (_esEdicion) _cargarCandidatos();
  }

  @override
  void dispose() {
    _nombre.dispose();
    super.dispose();
  }

  Future<void> _cargarCandidatos() async {
    try {
      final candidatos = await ref.read(departamentosApiProvider).candidatosSupervisor(widget.departamento!.id);
      if (mounted) setState(() => _candidatos = candidatos);
    } on ErrorApi catch (error) {
      if (mounted) setState(() => _error = error.mensaje);
    } catch (_) {
      if (mounted) setState(() => _error = mensajeSinConexion);
    }
  }

  Future<void> _guardar() async {
    if (!_clave.currentState!.validate()) return;
    setState(() {
      _enviando = true;
      _error = null;
    });
    try {
      final api = ref.read(departamentosApiProvider);
      final nombre = _nombre.text.trim();
      if (_esEdicion) {
        await api.editar(widget.departamento!.id, nombre, _supervisorId);
      } else {
        await api.crear(nombre);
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

  /// El supervisor actual siempre aparece como opción, aunque la API no lo liste entre los candidatos.
  List<SupervisorResumen> get _opciones {
    final actual = widget.departamento?.supervisor;
    final candidatos = _candidatos ?? [];
    if (actual == null || candidatos.any((c) => c.id == actual.id)) return candidatos;
    return [actual, ...candidatos];
  }

  @override
  Widget build(BuildContext context) {
    return AlertDialog(
      title: Text(_esEdicion ? 'Editar departamento' : 'Nuevo departamento'),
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
                if (_esEdicion && _candidatos != null)
                  DropdownButtonFormField<int?>(
                    initialValue: _supervisorId,
                    decoration: const InputDecoration(labelText: 'Supervisor'),
                    items: [
                      const DropdownMenuItem<int?>(value: null, child: Text('Sin supervisor')),
                      for (final candidato in _opciones)
                        DropdownMenuItem<int?>(value: candidato.id, child: Text(candidato.nombreCompleto)),
                    ],
                    onChanged: (valor) => setState(() => _supervisorId = valor),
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
