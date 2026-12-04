// Widget reutilizable (sobre `EtiquetaSuave`): el estado de un registro de horas extra con su color.
// Los pendientes son ámbar, Confirmada verde y Rechazada roja.

import 'package:material_ui/material_ui.dart';

import '../solicitudes/etiqueta_estado.dart';
import '../tema/etiqueta_suave.dart';
import '../tema/tema.dart';
import 'horas_extra_api.dart';

const _estiloPendiente = EstiloEtiqueta(
  fondo: colorAdvertenciaSuave,
  colorTexto: colorAdvertenciaOscuro,
  icono: Icons.schedule,
);
const _estiloConfirmada = EstiloEtiqueta(
  fondo: colorSecundarioSuave,
  colorTexto: colorSecundarioOscuro,
  icono: Icons.check_circle_outline,
);
const _estiloRechazada = EstiloEtiqueta(
  fondo: colorErrorSuave,
  colorTexto: colorErrorOscuro,
  icono: Icons.cancel_outlined,
);

/// Estilo de un estado de la API; uno desconocido se ve como pendiente.
EstiloEtiqueta estiloDeEstadoHorasExtra(String estado) => switch (estado) {
  'confirmada' => _estiloConfirmada,
  'rechazada' => _estiloRechazada,
  _ => _estiloPendiente,
};

class EtiquetaEstadoHorasExtra extends StatelessWidget {
  /// Estado como lo envía la API (por ejemplo `pendiente_rrhh`).
  final String estado;

  const EtiquetaEstadoHorasExtra({super.key, required this.estado});

  @override
  Widget build(BuildContext context) {
    final estilo = estiloDeEstadoHorasExtra(estado);
    return EtiquetaSuave(
      texto: etiquetasDeEstadoHorasExtra[estado] ?? estado,
      fondo: estilo.fondo,
      colorTexto: estilo.colorTexto,
      icono: estilo.icono,
    );
  }
}
