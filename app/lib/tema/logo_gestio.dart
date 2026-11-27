// Widget de presentación reutilizable: el logo de marca de Gestio Libre.
// Vive en un solo lugar para que login y cambio de contraseña lo muestren igual.

import 'package:material_ui/material_ui.dart';

class LogoGestio extends StatelessWidget {
  const LogoGestio({super.key});

  @override
  Widget build(BuildContext context) {
    return Image.asset(
      'assets/imagenes/logo_gestio_libre.png',
      width: 280,
      fit: BoxFit.contain,
      // Lectores de pantalla: el logo es la marca de la aplicación.
      semanticLabel: 'Gestio Libre',
    );
  }
}
