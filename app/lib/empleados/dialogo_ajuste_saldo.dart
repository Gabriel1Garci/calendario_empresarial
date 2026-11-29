// Patrón Formulario controlado: diálogo con el que RRHH suma o resta días al saldo de un empleado, con motivo obligatorio.
// Muestra cómo quedará el saldo, el historial de ajustes y, dentro del diálogo, el mensaje de la API ante un 400 o 409.

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../api/cliente_api.dart';
import '../saldo/lista_ajustes.dart';
import '../saldo/saldo_api.dart';
import '../tema/tema.dart';
import 'empleados_api.dart';

/// Máximo de caracteres del motivo (el mismo de la API).
const _largoMaximoMotivo = 300;

/// Número con punto o coma decimal y signo opcional (`+`, `-` o el menos tipográfico).
final _formatoDeDias = RegExp(r'^[+\-−]?\d+([.,]\d+)?$');

/// Días escritos por la persona -> texto con punto decimal y signo `-` ("−3,25" -> "-3.25"), o `null` si no es un número.
String? normalizarDias(String texto) {
  final limpio = texto.trim();
  if (!_formatoDeDias.hasMatch(limpio)) return null;
  final normalizado = limpio.replaceAll(',', '.').replaceAll('−', '-');
  return normalizado.startsWith('+') ? normalizado.substring(1) : normalizado;
}

/// Se cierra con `true` si el ajuste quedó guardado (la lista debe recargarse).
class DialogoAjusteSaldo extends ConsumerStatefulWidget {
  final Empleado empleado;

  const DialogoAjusteSaldo({super.key, required this.empleado});

  @override
  ConsumerState<DialogoAjusteSaldo> createState() => _EstadoDialogoAjusteSaldo();
}

class _EstadoDialogoAjusteSaldo extends ConsumerState<DialogoAjusteSaldo> {
  final _clave = GlobalKey<FormState>();
  final _dias = TextEditingController();
  final _motivo = TextEditingController();

  /// Historial de ajustes; `null` mientras carga o si falló (el ajuste se puede hacer igual).
  List<AjusteSaldo>? _historial;
  String? _error;
  bool _enviando = false;

  @override
  void initState() {
    super.initState();
    _cargarHistorial();
  }

  @override
  void dispose() {
    _dias.dispose();
    _motivo.dispose();
    super.dispose();
  }

  Future<void> _cargarHistorial() async {
    try {
      final detalle = await ref.read(empleadosApiProvider).detalle(widget.empleado.id);
      if (mounted) setState(() => _historial = detalle.ajustes);
    } catch (_) {
      // El historial es solo informativo: sin él se puede ajustar igual.
    }
  }

  /// Días ya normalizados, o `null` si el texto no es un número distinto de 0.
  String? get _diasValidos {
    final dias = normalizarDias(_dias.text);
    return (dias == null || double.parse(dias) == 0) ? null : dias;
  }

  /// "Quedará en N días." con los disponibles actuales más el ajuste escrito; vacío mientras los días no sean válidos.
  String? get _vistaDelResultado {
    final dias = _diasValidos;
    final actual = double.tryParse(widget.empleado.saldo.disponibles);
    if (dias == null || actual == null) return null;
    return 'Quedará en ${textoDeDias(actual + double.parse(dias))} días.';
  }

  Future<void> _guardar() async {
    if (!_clave.currentState!.validate()) return;
    setState(() {
      _enviando = true;
      _error = null;
    });
    try {
      await ref
          .read(empleadosApiProvider)
          .ajustar(widget.empleado.id, dias: _diasValidos!, motivo: _motivo.text.trim());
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
    final vista = _vistaDelResultado;
    final historial = _historial;
    return AlertDialog(
      title: Text('Ajustar saldo de ${widget.empleado.nombreCompleto}'),
      content: SizedBox(
        width: 460,
        child: Form(
          key: _clave,
          child: SingleChildScrollView(
            child: Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text('Disponibles ahora: ${widget.empleado.saldo.disponibles} días.'),
                TextFormField(
                  controller: _dias,
                  keyboardType: const TextInputType.numberWithOptions(decimal: true, signed: true),
                  // Se repinta para actualizar "Quedará en N días." mientras se escribe.
                  onChanged: (_) => setState(() {}),
                  decoration: const InputDecoration(labelText: 'Días (+ suma, − resta)'),
                  validator: (_) => _diasValidos == null ? 'Escribe un número de días distinto de 0.' : null,
                ),
                if (vista != null) Padding(padding: const EdgeInsets.only(top: 8), child: Text(vista)),
                TextFormField(
                  controller: _motivo,
                  maxLength: _largoMaximoMotivo,
                  maxLines: 2,
                  decoration: const InputDecoration(labelText: 'Motivo'),
                  validator: (texto) =>
                      (texto == null || texto.trim().isEmpty) ? 'Escribe el motivo del ajuste.' : null,
                ),
                if (historial != null && historial.isNotEmpty) ...[
                  const SizedBox(height: 8),
                  Text('Historial de ajustes', style: Theme.of(context).textTheme.titleSmall),
                  ListaAjustes(ajustes: historial),
                ],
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
