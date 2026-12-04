// Función de presentación reutilizable: pone la misma separación vertical entre los campos de un formulario,
// para que ninguno quede pegado al anterior.

import 'package:material_ui/material_ui.dart';

/// Separación entre campos de un formulario, en píxeles.
const separacionEntreCampos = 16.0;

/// Intercala un espacio de `separacionEntreCampos` entre cada par de widgets.
List<Widget> camposSeparados(List<Widget> campos) => [
  for (var i = 0; i < campos.length; i++) ...[
    if (i > 0) const SizedBox(height: separacionEntreCampos),
    campos[i],
  ],
];
