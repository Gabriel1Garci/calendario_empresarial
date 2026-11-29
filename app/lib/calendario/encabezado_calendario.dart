// Widget de presentación (contenedor): cabecera de las tarjetas de calendario, con icono, título, texto auxiliar y leyenda.
// En ancho amplio va en fila; en angosto se apila. La comparten la pantalla Calendario y Mi portal.

import 'package:material_ui/material_ui.dart';

import '../tema/tema.dart';
import 'leyenda.dart';

/// A partir de este ancho disponible el título y la leyenda van lado a lado.
const _anchoParaFila = 900.0;

class EncabezadoCalendario extends StatelessWidget {
  final String titulo;
  final String textoAuxiliar;

  /// Se pasa a la leyenda: `true` cuando se mira un departamento concreto.
  final bool conDiaLleno;

  const EncabezadoCalendario({super.key, required this.titulo, required this.textoAuxiliar, required this.conDiaLleno});

  @override
  Widget build(BuildContext context) {
    final tema = Theme.of(context).textTheme;
    final cabecera = Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Row(
          children: [
            const Icon(Icons.calendar_month, size: 24, color: colorPrimario),
            const SizedBox(width: 8),
            Flexible(
              child: Text(
                titulo,
                overflow: TextOverflow.ellipsis,
                style: tema.titleLarge!.copyWith(color: colorPrimario, fontWeight: FontWeight.w700),
              ),
            ),
          ],
        ),
        const SizedBox(height: 4),
        Text(textoAuxiliar, style: tema.bodySmall!.copyWith(color: colorNeutroOscuro)),
      ],
    );
    // Semantics aparte: sin él la cabecera se fusiona con los controles vecinos dentro de la tarjeta.
    return Semantics(
      container: true,
      child: LayoutBuilder(
        builder: (context, restricciones) => restricciones.maxWidth < _anchoParaFila
            ? Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  cabecera,
                  const SizedBox(height: 16),
                  Leyenda(conDiaLleno: conDiaLleno),
                ],
              )
            : Row(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Expanded(child: cabecera),
                  const SizedBox(width: 16),
                  // Sin Flexible la leyenda queda pegada al borde derecho de la tarjeta, no a media fila.
                  ConstrainedBox(
                    constraints: BoxConstraints(maxWidth: restricciones.maxWidth / 2),
                    child: Leyenda(conDiaLleno: conDiaLleno),
                  ),
                ],
              ),
      ),
    );
  }
}
