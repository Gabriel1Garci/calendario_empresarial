// Widget de presentación: panel informativo con las reglas reales de Ausencias y tardanzas.
// El texto cambia solo en lo que depende del rol: quién valida el registro.

import 'package:material_ui/material_ui.dart';

import '../tema/tema.dart';

class PanelComoFunciona extends StatelessWidget {
  /// RRHH registra ya validado; los demás esperan su decisión.
  final bool esRrhh;

  const PanelComoFunciona({super.key, required this.esRrhh});

  List<String> get _reglas => [
    'Registra hechos que ya ocurrieron: hasta 60 días atrás y nunca antes de la fecha de ingreso.',
    'Una ausencia abarca como máximo 31 días calendario; solo cuentan los días laborables que no son feriados.',
    'En una tardanza escribes la hora de llegada y el sistema calcula los minutos desde la hora de entrada. '
        'Si tenías un permiso por horas aprobado al inicio del turno, no se cuentan esos minutos.',
    'Elige un motivo de la lista o escribe uno en "Otro".',
    'No puede haber dos registros el mismo día, ni sobre un día cubierto por vacaciones o un permiso de día aprobados.',
    esRrhh
        ? 'Lo que registres queda validado de inmediato con la decisión que elijas, para ti o para otro empleado.'
        : 'RRHH revisa cada registro y lo marca como justificado o injustificado.',
  ];

  @override
  Widget build(BuildContext context) {
    final tema = Theme.of(context);
    return Card(
      child: Padding(
        padding: const EdgeInsets.all(24),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Row(
              children: [
                const Icon(Icons.info_outline, color: colorPrimario),
                const SizedBox(width: 8),
                Expanded(child: Text('Cómo funciona', style: tema.textTheme.titleMedium)),
              ],
            ),
            const SizedBox(height: 12),
            for (final regla in _reglas)
              Padding(
                padding: const EdgeInsets.only(bottom: 10),
                child: Row(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    const Padding(padding: EdgeInsets.only(top: 2, right: 8), child: Icon(Icons.check, size: 16)),
                    Expanded(child: Text(regla, style: tema.textTheme.bodyMedium)),
                  ],
                ),
              ),
          ],
        ),
      ),
    );
  }
}
