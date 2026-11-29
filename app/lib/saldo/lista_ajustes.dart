// Widget de presentación: lista de ajustes de saldo (días con signo, motivo, quién y cuándo). La comparten
// Mi portal y el diálogo de ajuste de RRHH, para que el historial se vea igual en los dos.

import 'package:material_ui/material_ui.dart';

import 'saldo_api.dart';

class ListaAjustes extends StatelessWidget {
  /// El más reciente primero, como lo envía la API.
  final List<AjusteSaldo> ajustes;

  const ListaAjustes({super.key, required this.ajustes});

  @override
  Widget build(BuildContext context) {
    return Column(
      children: [
        for (final ajuste in ajustes)
          ListTile(
            dense: true,
            title: Text('${diasConSigno(ajuste.dias)} días · ${ajuste.motivo}'),
            subtitle: Text('${ajuste.registradoPor} · ${ajuste.textoDeFecha}'),
          ),
      ],
    );
  }
}
