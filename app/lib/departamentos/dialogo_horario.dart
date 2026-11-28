// Patrón Formulario controlado: diálogo para cambiar el horario base de un departamento.
// Días con chips y horas en bloques de 30 minutos, así no se pueden elegir horas fuera de bloque.

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../api/cliente_api.dart';
import '../tema/tema.dart';
import 'departamentos_api.dart';

/// Horas del día cada 30 minutos: 00:00, 00:30 ... 23:30.
final List<String> horasEnBloques = [
  for (var hora = 0; hora < 24; hora++)
    for (final minuto in ['00', '30']) '${hora.toString().padLeft(2, '0')}:$minuto',
];

const List<int> opcionesDeAlmuerzo = [0, 30, 60, 90, 120, 150, 180];

/// Se cierra con `true` si guardó el horario.
class DialogoHorario extends ConsumerStatefulWidget {
  final Departamento departamento;

  const DialogoHorario({super.key, required this.departamento});

  @override
  ConsumerState<DialogoHorario> createState() => _EstadoDialogoHorario();
}

class _EstadoDialogoHorario extends ConsumerState<DialogoHorario> {
  late final Set<String> _dias = {...widget.departamento.horario.diasLaborables};
  late String? _entrada = _ofrecida(widget.departamento.horario.horaEntrada);
  late String? _salida = _ofrecida(widget.departamento.horario.horaSalida);
  late int? _almuerzo = _ofrecidoAlmuerzo(widget.departamento.horario.almuerzoMinutos);
  String? _error;
  bool _enviando = false;

  /// Solo se preselecciona una hora que exista entre las opciones del desplegable.
  String? _ofrecida(String hora) => horasEnBloques.contains(hora) ? hora : null;

  int? _ofrecidoAlmuerzo(int minutos) => opcionesDeAlmuerzo.contains(minutos) ? minutos : null;

  Future<void> _guardar() async {
    if (_dias.isEmpty) {
      setState(() => _error = 'Elige al menos un día laborable.');
      return;
    }
    if (_entrada == null || _salida == null || _almuerzo == null) {
      setState(() => _error = 'Completa la entrada, la salida y el almuerzo.');
      return;
    }
    setState(() {
      _enviando = true;
      _error = null;
    });
    try {
      await ref
          .read(departamentosApiProvider)
          .cambiarHorario(
            widget.departamento.id,
            // Siempre en orden de semana, sin importar en qué orden se marcaron.
            dias: diasDeLaSemana.where(_dias.contains).toList(),
            entrada: _entrada!,
            salida: _salida!,
            almuerzo: _almuerzo!,
          );
      if (mounted) Navigator.of(context).pop(true);
    } on ErrorApi catch (error) {
      if (mounted) setState(() => _error = error.mensaje);
    } catch (_) {
      if (mounted) setState(() => _error = mensajeSinConexion);
    } finally {
      if (mounted) setState(() => _enviando = false);
    }
  }

  DropdownButtonFormField<String> _desplegableDeHora(String etiqueta, String? valor, ValueChanged<String?> alCambiar) =>
      DropdownButtonFormField<String>(
        initialValue: valor,
        decoration: InputDecoration(labelText: etiqueta),
        items: [for (final hora in horasEnBloques) DropdownMenuItem(value: hora, child: Text(hora))],
        onChanged: alCambiar,
      );

  @override
  Widget build(BuildContext context) {
    return AlertDialog(
      title: Text('Horario de ${widget.departamento.nombre}'),
      content: SizedBox(
        width: 460,
        child: SingleChildScrollView(
          child: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Text('Días laborables', style: Theme.of(context).textTheme.bodySmall),
              const SizedBox(height: 8),
              Wrap(
                spacing: 8,
                children: [
                  for (final dia in diasDeLaSemana)
                    FilterChip(
                      label: Text(etiquetasDeDia[dia]!),
                      selected: _dias.contains(dia),
                      onSelected: (marcado) => setState(() => marcado ? _dias.add(dia) : _dias.remove(dia)),
                    ),
                ],
              ),
              const SizedBox(height: 4),
              Text('Elige 5 o 6 días (1 o 2 días libres por semana).', style: Theme.of(context).textTheme.bodySmall),
              const SizedBox(height: 8),
              _desplegableDeHora('Hora de entrada', _entrada, (valor) => setState(() => _entrada = valor)),
              _desplegableDeHora('Hora de salida', _salida, (valor) => setState(() => _salida = valor)),
              DropdownButtonFormField<int>(
                initialValue: _almuerzo,
                decoration: const InputDecoration(labelText: 'Almuerzo (minutos)'),
                items: [
                  for (final minutos in opcionesDeAlmuerzo) DropdownMenuItem(value: minutos, child: Text('$minutos')),
                ],
                onChanged: (valor) => setState(() => _almuerzo = valor),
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
