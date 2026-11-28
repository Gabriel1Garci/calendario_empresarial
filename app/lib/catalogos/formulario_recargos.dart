// Patrón Tabla de traducción + Formulario controlado: los 13 campos de recargos y topes salen de una sola tabla
// (clave de la API -> etiqueta en español y texto de ayuda); se envían como texto decimal.

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../api/cliente_api.dart';
import '../tema/tema.dart';
import 'catalogos_api.dart';

const _ayudaFactor = '1.25 = 25 % sobre la hora normal';
const _ayudaRecargo = '0.50 = 50 % adicional';

/// Un campo del formulario: la clave exacta que usa la API, cómo se llama para las personas y su ayuda.
class CampoRecargo {
  final String clave;
  final String etiqueta;
  final String? ayuda;

  const CampoRecargo(this.clave, this.etiqueta, [this.ayuda]);
}

/// En el orden en que se muestran.
const camposDeRecargos = [
  CampoRecargo('diurna_periodo_diurno', 'Jornada diurna · hora extra de día', _ayudaFactor),
  CampoRecargo('diurna_periodo_nocturno', 'Jornada diurna · hora extra de noche', _ayudaFactor),
  CampoRecargo(
    'mixta_iniciada_de_dia_periodo_diurno',
    'Jornada mixta iniciada de día · hora extra de día',
    _ayudaFactor,
  ),
  CampoRecargo(
    'mixta_iniciada_de_dia_periodo_nocturno',
    'Jornada mixta iniciada de día · hora extra de noche',
    _ayudaFactor,
  ),
  CampoRecargo(
    'mixta_iniciada_de_noche_periodo_diurno',
    'Jornada mixta iniciada de noche · hora extra de día',
    _ayudaFactor,
  ),
  CampoRecargo(
    'mixta_iniciada_de_noche_periodo_nocturno',
    'Jornada mixta iniciada de noche · hora extra de noche',
    _ayudaFactor,
  ),
  CampoRecargo('nocturna_periodo_diurno', 'Jornada nocturna · hora extra de día', _ayudaFactor),
  CampoRecargo('nocturna_periodo_nocturno', 'Jornada nocturna · hora extra de noche', _ayudaFactor),
  CampoRecargo('recargo_descanso_o_domingo', 'Recargo de descanso o domingo', _ayudaRecargo),
  CampoRecargo('recargo_feriado', 'Recargo de feriado', _ayudaRecargo),
  CampoRecargo('factor_exceso_art36', 'Factor por exceder el tope (art. 36)', _ayudaFactor),
  CampoRecargo('tope_diario_horas', 'Tope diario (horas)'),
  CampoRecargo('tope_semanal_horas', 'Tope semanal (horas)'),
];

class FormularioRecargos extends ConsumerStatefulWidget {
  /// Valores actuales, tal como los devolvió la API.
  final Map<String, String> valores;

  const FormularioRecargos({super.key, required this.valores});

  @override
  ConsumerState<FormularioRecargos> createState() => _EstadoFormularioRecargos();
}

class _EstadoFormularioRecargos extends ConsumerState<FormularioRecargos> {
  late final Map<String, TextEditingController> _controladores = {
    for (final campo in camposDeRecargos) campo.clave: TextEditingController(text: widget.valores[campo.clave]),
  };
  String? _error;
  String? _aviso;
  bool _enviando = false;

  @override
  void dispose() {
    for (final controlador in _controladores.values) {
      controlador.dispose();
    }
    super.dispose();
  }

  Future<void> _guardar() async {
    setState(() {
      _enviando = true;
      _error = null;
      _aviso = null;
    });
    try {
      final valores = {for (final campo in camposDeRecargos) campo.clave: _controladores[campo.clave]!.text.trim()};
      await ref.read(catalogosApiProvider).guardarRecargos(valores);
      if (mounted) setState(() => _aviso = 'Recargos guardados.');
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
    return Align(
      alignment: Alignment.topLeft,
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 560),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            for (final campo in camposDeRecargos)
              Padding(
                padding: const EdgeInsets.only(bottom: 12),
                child: TextFormField(
                  controller: _controladores[campo.clave],
                  keyboardType: const TextInputType.numberWithOptions(decimal: true),
                  decoration: InputDecoration(labelText: campo.etiqueta, helperText: campo.ayuda),
                ),
              ),
            if (_error != null) Text(_error!, style: TextStyle(color: Theme.of(context).colorScheme.error)),
            if (_aviso != null) Text(_aviso!),
            const SizedBox(height: 12),
            FilledButton(
              style: FilledButton.styleFrom(minimumSize: tamanoBotonDialogo),
              onPressed: _enviando ? null : _guardar,
              child: const Text('Guardar'),
            ),
          ],
        ),
      ),
    );
  }
}
