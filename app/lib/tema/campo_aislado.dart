// Widget de presentación reutilizable: un `TextFormField` con su propio nodo de accesibilidad.
// Dentro de una `Card`, sin `Semantics(container: true)` el campo se fusiona con la tarjeta (ver Known Issues).

import 'package:material_ui/material_ui.dart';

class CampoAislado extends StatelessWidget {
  final String etiqueta;
  final TextEditingController? controlador;
  final bool soloLectura;
  final VoidCallback? alTocar;
  final Widget? icono;
  final String? Function(String?)? validar;
  final ValueChanged<String>? alCambiar;
  final int? largoMaximo;
  final int lineas;
  final String? pista;

  const CampoAislado({
    super.key,
    required this.etiqueta,
    this.controlador,
    this.soloLectura = false,
    this.alTocar,
    this.icono,
    this.validar,
    this.alCambiar,
    this.largoMaximo,
    this.lineas = 1,
    this.pista,
  });

  @override
  Widget build(BuildContext context) => Semantics(
    container: true,
    child: TextFormField(
      controller: controlador,
      readOnly: soloLectura,
      onTap: alTocar,
      onChanged: alCambiar,
      maxLength: largoMaximo,
      maxLines: lineas,
      validator: validar,
      decoration: InputDecoration(labelText: etiqueta, suffixIcon: icono, hintText: pista),
    ),
  );
}
