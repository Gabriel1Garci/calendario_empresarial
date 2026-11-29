// Patrón Formulario controlado: diálogo con el que RRHH completa la fecha de ingreso y el salario de un empleado.
// Solo envía lo que cambió y muestra dentro del diálogo el mensaje de la API ante un 400 o 409.

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../api/cliente_api.dart';
import '../feriados/feriados_api.dart';
import '../tema/tema.dart';
import 'empleados_api.dart';

/// La API rechaza fechas de ingreso anteriores a 1950.
final _primeraFechaPosible = DateTime(1950);

/// Se cierra con `true` si los datos quedaron guardados (la lista debe recargarse).
class DialogoDatosLaborales extends ConsumerStatefulWidget {
  final Empleado empleado;

  const DialogoDatosLaborales({super.key, required this.empleado});

  @override
  ConsumerState<DialogoDatosLaborales> createState() => _EstadoDialogoDatosLaborales();
}

class _EstadoDialogoDatosLaborales extends ConsumerState<DialogoDatosLaborales> {
  late final _fechaIngreso = TextEditingController(text: widget.empleado.fechaIngreso);
  late final _salario = TextEditingController(text: widget.empleado.salarioMensual);
  String? _error;
  bool _enviando = false;

  @override
  void dispose() {
    _fechaIngreso.dispose();
    _salario.dispose();
    super.dispose();
  }

  Future<void> _elegirFecha() async {
    final hoy = DateTime.now();
    final actual = DateTime.tryParse(_fechaIngreso.text) ?? hoy;
    final elegida = await showDatePicker(
      context: context,
      initialDate: actual.isAfter(hoy) ? hoy : actual,
      firstDate: _primeraFechaPosible,
      // La fecha de ingreso no puede ser futura.
      lastDate: hoy,
    );
    if (elegida != null) _fechaIngreso.text = fechaParaApi(elegida);
  }

  /// Texto cambiado y no vacío, o `null` si no hay cambio (vaciar un dato no lo borra: la API no lo permite).
  String? _cambio(TextEditingController campo, String? original) {
    final texto = campo.text.trim();
    return (texto.isEmpty || texto == original) ? null : texto;
  }

  Future<void> _guardar() async {
    final fecha = _cambio(_fechaIngreso, widget.empleado.fechaIngreso);
    final salario = _cambio(_salario, widget.empleado.salarioMensual);
    if (fecha == null && salario == null) {
      setState(() => _error = 'No hay cambios que guardar.');
      return;
    }
    setState(() {
      _enviando = true;
      _error = null;
    });
    try {
      await ref
          .read(empleadosApiProvider)
          .cambiarDatosLaborales(widget.empleado.id, fechaIngreso: fecha, salarioMensual: salario);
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
      title: Text('Datos laborales de ${widget.empleado.nombreCompleto}'),
      content: SizedBox(
        width: 420,
        child: SingleChildScrollView(
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              TextFormField(
                controller: _fechaIngreso,
                readOnly: true,
                onTap: _elegirFecha,
                decoration: const InputDecoration(
                  labelText: 'Fecha de ingreso',
                  suffixIcon: Icon(Icons.calendar_today),
                ),
              ),
              TextFormField(
                controller: _salario,
                keyboardType: const TextInputType.numberWithOptions(decimal: true),
                decoration: const InputDecoration(labelText: 'Salario mensual'),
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
