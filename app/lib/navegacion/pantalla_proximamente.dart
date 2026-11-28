// Widget de presentación: pantalla provisional para las secciones que aún no existen (Feriados, Catálogos).

import 'package:material_ui/material_ui.dart';

import 'barra_superior.dart';

class PantallaProximamente extends StatelessWidget {
  const PantallaProximamente({super.key});

  @override
  Widget build(BuildContext context) => const MarcoPantalla(cuerpo: Center(child: Text('Próximamente')));
}
