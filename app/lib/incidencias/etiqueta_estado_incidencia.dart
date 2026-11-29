// Widget reutilizable (sobre `EtiquetaSuave`): el estado de una incidencia con su color.
// Por validar es ámbar, Justificada verde e Injustificada roja.

import 'package:material_ui/material_ui.dart';

import '../solicitudes/etiqueta_estado.dart';
import '../tema/etiqueta_suave.dart';
import '../tema/tema.dart';
import 'incidencias_api.dart';

const _estiloPorValidar = EstiloEtiqueta(
  fondo: colorAdvertenciaSuave,
  colorTexto: colorAdvertenciaOscuro,
  icono: Icons.schedule,
);
const _estiloJustificada = EstiloEtiqueta(
  fondo: colorSecundarioSuave,
  colorTexto: colorSecundarioOscuro,
  icono: Icons.check_circle_outline,
);
const _estiloInjustificada = EstiloEtiqueta(
  fondo: colorErrorSuave,
  colorTexto: colorErrorOscuro,
  icono: Icons.cancel_outlined,
);

/// Estilo de un estado de la API; uno desconocido se ve como "por validar".
EstiloEtiqueta estiloDeEstadoIncidencia(String estado) => switch (estado) {
  'justificada' => _estiloJustificada,
  'injustificada' => _estiloInjustificada,
  _ => _estiloPorValidar,
};

class EtiquetaEstadoIncidencia extends StatelessWidget {
  /// Estado como lo envía la API (por ejemplo `justificada`).
  final String estado;

  const EtiquetaEstadoIncidencia({super.key, required this.estado});

  @override
  Widget build(BuildContext context) {
    final estilo = estiloDeEstadoIncidencia(estado);
    return EtiquetaSuave(
      texto: etiquetasDeEstadoIncidencia[estado] ?? estado,
      fondo: estilo.fondo,
      colorTexto: estilo.colorTexto,
      icono: estilo.icono,
    );
  }
}
