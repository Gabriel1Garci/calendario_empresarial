// Widget de presentación reutilizable: desplegable de filtro con etiqueta, dentro de un `Semantics` para que se
// encuentre por su nombre. Lo usan el Panel de Gerencia y la Auditoría.

import 'package:material_ui/material_ui.dart';

/// Desplegable con etiqueta de un ancho fijo. `valor` debe ser una de las `opciones` (o `null` si hay una opción nula).
class FiltroDesplegable<T> extends StatelessWidget {
  final double ancho;
  final String etiqueta;
  final T valor;
  final List<DropdownMenuItem<T>> opciones;
  final void Function(T?) alCambiar;

  const FiltroDesplegable({
    super.key,
    required this.ancho,
    required this.etiqueta,
    required this.valor,
    required this.opciones,
    required this.alCambiar,
  });

  @override
  Widget build(BuildContext context) => Semantics(
    label: etiqueta,
    container: true,
    child: SizedBox(
      width: ancho,
      child: DropdownButtonFormField<T>(
        // La clave con el valor y la cantidad de opciones reconstruye el campo al limpiar o al llegar la lista.
        key: ValueKey('$etiqueta-$valor-${opciones.length}'),
        initialValue: valor,
        isExpanded: true,
        decoration: InputDecoration(labelText: etiqueta, isDense: true),
        items: opciones,
        onChanged: alCambiar,
      ),
    ),
  );
}
