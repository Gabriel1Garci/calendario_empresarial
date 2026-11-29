// Widget de presentación reutilizable: una etiqueta rectangular de color suave, con icono opcional.
// La usan los estados de las solicitudes, el departamento y el saldo de la tabla de empleados.

import 'package:material_ui/material_ui.dart';

class EtiquetaSuave extends StatelessWidget {
  final String texto;
  final Color fondo;
  final Color colorTexto;
  final IconData? icono;

  const EtiquetaSuave({super.key, required this.texto, required this.fondo, required this.colorTexto, this.icono});

  @override
  Widget build(BuildContext context) {
    final estilo = Theme.of(context).textTheme.labelMedium?.copyWith(color: colorTexto, fontWeight: FontWeight.w700);
    return Container(
      color: fondo,
      padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 4),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          if (icono != null) ...[Icon(icono, size: 14, color: colorTexto), const SizedBox(width: 6)],
          Flexible(
            child: Text(texto, style: estilo, overflow: TextOverflow.ellipsis),
          ),
        ],
      ),
    );
  }
}
