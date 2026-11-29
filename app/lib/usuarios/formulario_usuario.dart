// Patrón Formulario controlado: cada campo tiene su controlador y el estado del formulario
// vive en este widget; al guardar arma el cuerpo JSON y llama a la API. Sirve para crear y editar.
// Los roles que ofrece dependen de quién lo usa; si no puede cambiar el rol, lo muestra de solo lectura.

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../api/cliente_api.dart';
import '../auth/sesion.dart';
import '../departamentos/lista_departamentos.dart';
import '../tema/tema.dart';
import 'roles.dart';
import 'usuarios_api.dart';

/// Diálogo de alta (`usuario == null`) o edición. Se cierra con `true` si guardó algo.
class FormularioUsuario extends ConsumerStatefulWidget {
  final UsuarioAdmin? usuario;

  const FormularioUsuario({super.key, this.usuario});

  @override
  ConsumerState<FormularioUsuario> createState() => _EstadoFormularioUsuario();
}

class _EstadoFormularioUsuario extends ConsumerState<FormularioUsuario> {
  final _clave = GlobalKey<FormState>();
  late final _nombre = TextEditingController(text: widget.usuario?.nombre);
  late final _apellido = TextEditingController(text: widget.usuario?.apellido);
  late final _cedula = TextEditingController(text: widget.usuario?.cedula);
  late final _correo = TextEditingController(text: widget.usuario?.correo);
  late final _fechaIngreso = TextEditingController(text: widget.usuario?.fechaIngreso);
  late final _salario = TextEditingController(text: widget.usuario?.salarioMensual);
  final _contrasena = TextEditingController();
  late String? _rol = widget.usuario?.rol;
  late int? _departamentoId = widget.usuario?.departamentoId;

  /// Mensaje de la API (400/409) que se muestra dentro del diálogo.
  String? _error;
  bool _enviando = false;

  bool get _esEdicion => widget.usuario != null;

  @override
  void dispose() {
    for (final controlador in [_nombre, _apellido, _cedula, _correo, _fechaIngreso, _salario, _contrasena]) {
      controlador.dispose();
    }
    super.dispose();
  }

  String? _obligatorio(String? valor) => (valor == null || valor.trim().isEmpty) ? 'Obligatorio' : null;

  /// Fecha y salario son opcionales al crear, pero la API no puede borrarlos al editar:
  /// si ya tenían valor, vaciarlos se rechaza aquí en vez de ignorarse sin avisar.
  String? Function(String?) _noVaciar(String? valorGuardado) => (valor) {
    final tenia = valorGuardado != null && valorGuardado.isNotEmpty;
    return (tenia && (valor == null || valor.trim().isEmpty)) ? 'Este dato no se puede dejar vacío.' : null;
  };

  Future<void> _elegirFecha() async {
    final actual = DateTime.tryParse(_fechaIngreso.text) ?? DateTime.now();
    final elegida = await showDatePicker(
      context: context,
      initialDate: actual,
      firstDate: DateTime(1990),
      lastDate: DateTime(2100),
    );
    if (elegida == null) return;
    // La API espera YYYY-MM-DD.
    final mes = elegida.month.toString().padLeft(2, '0');
    final dia = elegida.day.toString().padLeft(2, '0');
    _fechaIngreso.text = '${elegida.year}-$mes-$dia';
  }

  /// Campos del formulario; al editar solo los que cambiaron respecto al usuario original.
  Map<String, dynamic> _armarCuerpo() {
    final todos = <String, dynamic>{
      'nombre': _nombre.text.trim(),
      'apellido': _apellido.text.trim(),
      'cedula': _cedula.text.trim(),
      'correo': _correo.text.trim(),
      'rol': _rol,
      'departamento_id': _departamentoId,
      if (_fechaIngreso.text.isNotEmpty) 'fecha_ingreso': _fechaIngreso.text,
      // Se envía como cadena: rust_decimal la acepta y no se pierden decimales.
      if (_salario.text.trim().isNotEmpty) 'salario_mensual': _salario.text.trim(),
    };
    final original = widget.usuario;
    if (original == null) return {...todos, 'contrasena_inicial': _contrasena.text};
    final anteriores = <String, dynamic>{
      'nombre': original.nombre,
      'apellido': original.apellido,
      'cedula': original.cedula,
      'correo': original.correo,
      'rol': original.rol,
      'departamento_id': original.departamentoId,
      'fecha_ingreso': original.fechaIngreso,
      'salario_mensual': original.salarioMensual,
    };
    return {
      for (final campo in todos.entries)
        // `departamento_id` (también `null`, que quita el departamento) solo va si cambió: un formulario viejo no debe moverlo.
        if (campo.value != anteriores[campo.key]) campo.key: campo.value,
    };
  }

  Future<void> _guardar() async {
    if (!_clave.currentState!.validate()) return;
    final cuerpo = _armarCuerpo();
    if (_esEdicion && cuerpo.isEmpty) {
      Navigator.of(context).pop(false);
      return;
    }
    setState(() {
      _enviando = true;
      _error = null;
    });
    try {
      final api = ref.read(usuariosApiProvider);
      if (_esEdicion) {
        await api.editar(widget.usuario!.id, cuerpo);
      } else {
        await api.crear(cuerpo);
      }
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
    // Si la lista de departamentos no cargó, el desplegable se omite y se conserva el departamento actual.
    final departamentos = ref.watch(listaDepartamentosProvider).value;
    final rolActor = ref.watch(sesionProvider).value?.rol ?? '';
    final rolOriginal = widget.usuario?.rol;
    final rolEditable = rolOriginal == null || puedeCambiarRol(rolActor, rolOriginal);
    return AlertDialog(
      title: Text(_esEdicion ? 'Editar usuario' : 'Nuevo usuario'),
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
                  validator: _obligatorio,
                ),
                TextFormField(
                  controller: _apellido,
                  decoration: const InputDecoration(labelText: 'Apellido'),
                  validator: _obligatorio,
                ),
                TextFormField(
                  controller: _cedula,
                  decoration: const InputDecoration(labelText: 'Cédula'),
                  validator: _obligatorio,
                ),
                TextFormField(
                  controller: _correo,
                  decoration: const InputDecoration(labelText: 'Correo'),
                  keyboardType: TextInputType.emailAddress,
                  validator: _obligatorio,
                ),
                if (rolEditable)
                  DropdownButtonFormField<String>(
                    initialValue: _rol,
                    decoration: const InputDecoration(labelText: 'Rol'),
                    items: [
                      for (final rol in rolesQuePuedeDar(rolActor))
                        DropdownMenuItem(value: rol, child: Text(nombresDeRol[rol]!)),
                    ],
                    onChanged: (valor) => setState(() => _rol = valor),
                    validator: _obligatorio,
                  )
                else
                  TextFormField(
                    initialValue: nombresDeRol[rolOriginal] ?? rolOriginal,
                    readOnly: true,
                    decoration: const InputDecoration(
                      labelText: 'Rol',
                      helperText: 'Este rol solo lo cambia el Administrador.',
                    ),
                  ),
                if (departamentos != null)
                  DropdownButtonFormField<int?>(
                    initialValue: departamentos.any((d) => d.id == _departamentoId) ? _departamentoId : null,
                    decoration: const InputDecoration(labelText: 'Departamento'),
                    items: [
                      const DropdownMenuItem<int?>(value: null, child: Text('Sin departamento')),
                      for (final departamento in departamentos)
                        DropdownMenuItem<int?>(value: departamento.id, child: Text(departamento.nombre)),
                    ],
                    onChanged: (valor) => setState(() => _departamentoId = valor),
                  ),
                TextFormField(
                  controller: _fechaIngreso,
                  readOnly: true,
                  onTap: _elegirFecha,
                  validator: _noVaciar(widget.usuario?.fechaIngreso),
                  decoration: const InputDecoration(
                    labelText: 'Fecha de ingreso',
                    suffixIcon: Icon(Icons.calendar_today),
                  ),
                ),
                TextFormField(
                  controller: _salario,
                  keyboardType: const TextInputType.numberWithOptions(decimal: true),
                  decoration: const InputDecoration(labelText: 'Salario mensual'),
                  validator: _noVaciar(widget.usuario?.salarioMensual),
                ),
                if (!_esEdicion)
                  TextFormField(
                    controller: _contrasena,
                    obscureText: true,
                    decoration: const InputDecoration(
                      labelText: 'Contraseña inicial',
                      helperText: 'Mínimo 10 caracteres.',
                    ),
                    validator: _obligatorio,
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
