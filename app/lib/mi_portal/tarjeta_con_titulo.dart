// Widget de presentación (contenedor): tarjeta blanca con un título dentro y el contenido debajo.
// La comparten las últimas solicitudes y los ajustes de saldo de Mi portal.

import 'package:material_ui/material_ui.dart';

class TarjetaConTitulo extends StatelessWidget {
  final String titulo;
  final Widget hijo;

  const TarjetaConTitulo({super.key, required this.titulo, required this.hijo});

  @override
  Widget build(BuildContext context) {
    return Card(
      margin: EdgeInsets.zero,
      // Ancho completo aunque el contenido sea corto (por ejemplo, sin solicitudes).
      child: Container(
        width: double.infinity,
        padding: const EdgeInsets.all(20),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text(titulo, style: Theme.of(context).textTheme.titleLarge),
            const SizedBox(height: 12),
            hijo,
          ],
        ),
      ),
    );
  }
}
