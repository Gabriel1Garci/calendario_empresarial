// Widget de presentación reutilizable: el logo de marca de Gestio Libre.
// Vive en un solo lugar para que login, cambio de contraseña y barra superior lo muestren igual.

import 'package:material_ui/material_ui.dart';

class LogoGestio extends StatelessWidget {
  /// Si se indica, el logo se ajusta a esa altura (barra superior); si no, usa el ancho grande de las pantallas de acceso.
  final double? altura;

  const LogoGestio({super.key, this.altura});

  @override
  Widget build(BuildContext context) {
    return Image.asset(
      'assets/imagenes/logo_gestio_libre.png',
      width: altura == null ? 280 : null,
      height: altura,
      fit: BoxFit.contain,
      // Lectores de pantalla: el logo es la marca de la aplicación.
      semanticLabel: 'Gestio Libre',
    );
  }
}
