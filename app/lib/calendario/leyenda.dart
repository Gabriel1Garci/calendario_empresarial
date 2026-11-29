// Widget de presentación: la leyenda de colores (Vacaciones, Permiso, Feriado y, con un departamento a la vista, Día lleno).
// Ausencia, tardanza y horas extra se agregan cuando existan datos (rebanada 5).

import 'package:material_ui/material_ui.dart';

import '../tema/tema.dart';
import 'estilo_evento.dart';

class Leyenda extends StatelessWidget {
  /// `true` cuando se mira un departamento concreto: solo ahí existe el candado de "Día lleno".
  final bool conDiaLleno;

  const Leyenda({super.key, this.conDiaLleno = false});

  @override
  Widget build(BuildContext context) {
    return Wrap(
      spacing: 8,
      runSpacing: 8,
      children: [
        for (final tipo in ['vacaciones', 'permiso_dia', 'feriado']) _ItemLeyenda.deTipo(estiloDeTipo(tipo)),
        if (conDiaLleno)
          const _ItemLeyenda(
            texto: 'Día lleno',
            fondo: colorErrorSuave,
            color: colorErrorOscuro,
            marca: Icon(Icons.lock, size: 12, color: colorErrorOscuro),
          ),
      ],
    );
  }
}

/// Una etiqueta de la leyenda: marca de color (cuadro o icono) y texto.
class _ItemLeyenda extends StatelessWidget {
  final String texto;
  final Color fondo;
  final Color color;
  final Widget marca;

  const _ItemLeyenda({required this.texto, required this.fondo, required this.color, required this.marca});

  factory _ItemLeyenda.deTipo(EstiloEvento estilo) => _ItemLeyenda(
    texto: estilo.etiqueta,
    fondo: estilo.fondo,
    color: estilo.texto,
    marca: Container(width: 12, height: 12, color: estilo.texto),
  );

  @override
  Widget build(BuildContext context) {
    return Container(
      color: fondo,
      padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 4),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          marca,
          const SizedBox(width: 6),
          Text(
            texto,
            style: Theme.of(context).textTheme.labelMedium!.copyWith(color: color, fontWeight: FontWeight.w700),
          ),
        ],
      ),
    );
  }
}
