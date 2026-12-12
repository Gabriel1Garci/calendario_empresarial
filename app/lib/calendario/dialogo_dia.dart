// Widget de presentación (diálogo informativo): el detalle de un día (`DetalleDia`) dentro de un `AlertDialog`.
// Se usa cuando no cabe el panel al lado de la cuadrícula (ver `CalendarioConDetalle`). Se cierra con Cerrar o
// con Escape y se desplaza si hay muchas personas.

import 'package:material_ui/material_ui.dart';

import 'calendario_api.dart';
import 'detalle_dia.dart';
import 'etiqueta_dia.dart';

class DialogoDia extends StatelessWidget {
  final DateTime dia;
  final CalendarioEquipo calendario;

  const DialogoDia({super.key, required this.dia, required this.calendario});

  @override
  Widget build(BuildContext context) {
    return AlertDialog(
      title: Text('${diaYMes(dia)} de ${dia.year}'),
      scrollable: true,
      content: SizedBox(
        width: 420,
        child: DetalleDia(dia: dia, calendario: calendario),
      ),
      actions: [TextButton(onPressed: () => Navigator.of(context).pop(), child: const Text('Cerrar'))],
    );
  }
}
