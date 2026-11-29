// Widget de presentación reutilizable: mensaje de error de una sección con su botón para volver a pedirla.

import 'package:material_ui/material_ui.dart';

class ErrorConReintento extends StatelessWidget {
  final String mensaje;
  final VoidCallback alReintentar;

  const ErrorConReintento({super.key, required this.mensaje, required this.alReintentar});

  @override
  Widget build(BuildContext context) => Row(
    children: [
      Flexible(child: Text(mensaje)),
      const SizedBox(width: 12),
      TextButton(onPressed: alReintentar, child: const Text('Reintentar')),
    ],
  );
}
