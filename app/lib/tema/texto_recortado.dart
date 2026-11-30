// Widget de presentación reutilizable: texto de una sola línea con ancho máximo, puntos suspensivos y Tooltip
// con el texto completo. Evita que un texto largo (motivo "Otro", comentario) ensanche una tabla.

import 'package:material_ui/material_ui.dart';

/// Ancho máximo por defecto de una celda con texto libre.
const anchoMaximoDeTexto = 280.0;

class TextoRecortado extends StatelessWidget {
  final String texto;
  final TextStyle? estilo;
  final double anchoMaximo;

  const TextoRecortado({super.key, required this.texto, this.estilo, this.anchoMaximo = anchoMaximoDeTexto});

  @override
  Widget build(BuildContext context) => ConstrainedBox(
    constraints: BoxConstraints(maxWidth: anchoMaximo),
    child: Tooltip(
      message: texto,
      child: Text(texto, maxLines: 1, overflow: TextOverflow.ellipsis, style: estilo),
    ),
  );
}
