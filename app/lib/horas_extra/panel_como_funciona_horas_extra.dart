// Widget de presentación: panel informativo con las reglas reales de Horas extra.
// El texto cambia solo en lo que depende del rol: quién aprueba el registro.

import 'package:material_ui/material_ui.dart';

import '../tema/tema.dart';

class PanelComoFuncionaHorasExtra extends StatelessWidget {
  /// El supervisor no tiene quien lo apruebe: lo suyo va directo a RRHH.
  final bool esSupervisor;

  const PanelComoFuncionaHorasExtra({super.key, required this.esSupervisor});

  List<String> get _reglas => [
    'Registra horas que ya ocurrieron: hasta 60 días atrás y nunca antes de la fecha de ingreso.',
    'Deben ser fuera de tu horario, salvo en un día libre o un feriado.',
    'Las horas van en bloques de 30 minutos. Si pasan de la medianoche, marca "Termina al día siguiente".',
    'El recargo lo calcula el sistema; lo verás en el desglose de cada registro.',
    esSupervisor
        ? 'Lo tuyo no necesita aprobación de supervisor: va directo a RRHH, que lo confirma.'
        : 'Primero el supervisor aprueba y RRHH confirma. Si lo rechazan, verás el motivo.',
    'La ley fija topes de 3 h al día y 9 h por semana. Si los superas, el exceso lleva un recargo adicional, '
        'pero puedes registrar las horas igual.',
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
