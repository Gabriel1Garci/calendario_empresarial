// Widget de presentación + función pura: círculo con las iniciales de una persona, que va antes de su nombre.
// Es decorativo: se excluye de la semántica porque el nombre ya se lee en la celda.

import 'package:material_ui/material_ui.dart';

import '../tema/tema.dart';

/// Iniciales (máximo dos, en mayúscula) de las dos primeras palabras: "Luis Pérez Gómez" -> "LP".
String inicialesDe(String nombreCompleto) {
  final palabras = nombreCompleto.trim().split(RegExp(r'\s+')).where((palabra) => palabra.isNotEmpty);
  return palabras.take(2).map((palabra) => palabra.substring(0, 1)).join().toUpperCase();
}

class CirculoIniciales extends StatelessWidget {
  final String nombreCompleto;

  const CirculoIniciales({super.key, required this.nombreCompleto});

  @override
  Widget build(BuildContext context) {
    return ExcludeSemantics(
      child: Container(
        width: 36,
        height: 36,
        alignment: Alignment.center,
        decoration: const BoxDecoration(color: colorPrimarioSuave, shape: BoxShape.circle),
        child: Text(
          inicialesDe(nombreCompleto),
          style: Theme.of(context).textTheme.labelMedium?.copyWith(color: colorPrimario, fontWeight: FontWeight.w800),
        ),
      ),
    );
  }
}
