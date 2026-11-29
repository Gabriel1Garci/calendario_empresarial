// Patrón Estrategia sencilla (tabla de estilos) + widget reutilizable: cada estado de una solicitud
// tiene su estilo (colores e icono) y `EtiquetaEstado` lo muestra con el texto de `etiquetasDeEstadoSolicitud`.

import 'package:material_ui/material_ui.dart';

import '../tema/etiqueta_suave.dart';
import '../tema/tema.dart';
import 'solicitudes_api.dart';

/// Cómo se ve la etiqueta de un estado.
class EstiloEtiqueta {
  final Color fondo;
  final Color colorTexto;
  final IconData icono;

  const EstiloEtiqueta({required this.fondo, required this.colorTexto, required this.icono});
}

const _estiloAprobada = EstiloEtiqueta(
  fondo: colorSecundarioSuave,
  colorTexto: colorSecundarioOscuro,
  icono: Icons.check_circle_outline,
);
const _estiloPendiente = EstiloEtiqueta(
  fondo: colorAdvertenciaSuave,
  colorTexto: colorAdvertenciaOscuro,
  icono: Icons.schedule,
);
const _estiloDevuelta = EstiloEtiqueta(
  fondo: colorAdvertenciaSuave,
  colorTexto: colorAdvertenciaOscuro,
  icono: Icons.replay,
);
const _estiloRechazada = EstiloEtiqueta(
  fondo: colorErrorSuave,
  colorTexto: colorErrorOscuro,
  icono: Icons.cancel_outlined,
);
const _estiloCancelada = EstiloEtiqueta(fondo: colorNeutroSuave, colorTexto: colorNeutroOscuro, icono: Icons.block);

/// Estilo de un estado de la API; un estado desconocido se ve como cancelada (gris).
EstiloEtiqueta estiloDeEstadoSolicitud(String estado) => switch (estado) {
  'aprobada' => _estiloAprobada,
  'pendiente_supervisor' || 'pendiente_rrhh' => _estiloPendiente,
  'devuelta' => _estiloDevuelta,
  'rechazada' => _estiloRechazada,
  _ => _estiloCancelada,
};

class EtiquetaEstado extends StatelessWidget {
  /// Estado como lo envía la API (por ejemplo `pendiente_rrhh`).
  final String estado;

  const EtiquetaEstado({super.key, required this.estado});

  @override
  Widget build(BuildContext context) {
    final estilo = estiloDeEstadoSolicitud(estado);
    return EtiquetaSuave(
      texto: etiquetasDeEstadoSolicitud[estado] ?? estado,
      fondo: estilo.fondo,
      colorTexto: estilo.colorTexto,
      icono: estilo.icono,
    );
  }
}
