// Widget de presentación reutilizable: lo que reemplaza a los botones de decisión cuando el registro es de quien tiene
// la sesión (nadie decide lo propio; lo decide otra persona de RRHH).

import 'package:material_ui/material_ui.dart';

/// Texto que muestran las bandejas en la celda de acciones de un registro propio.
const textoRegistroPropio = 'Es tuyo: lo decide otra persona de RRHH';

class AvisoRegistroPropio extends StatelessWidget {
  const AvisoRegistroPropio({super.key});

  @override
  Widget build(BuildContext context) => const Text(textoRegistroPropio);
}
