// Función pura: la duración de una solicitud como se muestra en Mi portal.
// Vacaciones cuentan días calendario; un permiso por horas muestra sus horas; un permiso de día, 1 día.

import '../saldo/saldo_api.dart';
import '../solicitudes/solicitudes_api.dart';

String duracionDeSolicitud(Solicitud solicitud) {
  if (solicitud.tipo == 'permiso_horas') return '${solicitud.horas ?? '—'} horas';
  final dias = solicitud.tipo == 'vacaciones' ? diasCalendario(solicitud.fechaInicio, solicitud.fechaFin) : 1;
  return dias == 1 ? '1 día' : '$dias días';
}
