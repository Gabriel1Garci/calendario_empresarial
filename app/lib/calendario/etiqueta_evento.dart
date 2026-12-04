// Widget de presentación: la tira de color de un evento dentro de una celda (una línea en el mes; con tipo y
// horario en la semana). Los colores salen de `estiloDeTipo`; el texto largo se corta con puntos suspensivos.

import 'package:material_ui/material_ui.dart';

import 'calendario_api.dart';
import 'estilo_evento.dart';

/// Texto de un evento propio: "Mis vacaciones", "Mi permiso"...
String textoEventoPropio(EventoCalendario evento) => switch (evento.tipo) {
  'vacaciones' => 'Mis vacaciones',
  'permiso_dia' || 'permiso_horas' => 'Mi permiso',
  'horas_extra' => 'Mis horas extra',
  _ => 'Mi ${estiloDeTipo(evento.tipo).etiqueta.toLowerCase()}',
};

/// "09:00 – 11:00" si el evento tiene horario; null si ocupa el día completo.
String? horarioDelEvento(EventoCalendario evento) =>
    evento.horaInicio == null || evento.horaFin == null ? null : '${evento.horaInicio} – ${evento.horaFin}';

class EtiquetaEvento extends StatelessWidget {
  final EventoCalendario evento;

  /// En la semana se agrega una segunda línea con el tipo y el horario.
  final bool detallada;

  const EtiquetaEvento({super.key, required this.evento, this.detallada = false});

  @override
  Widget build(BuildContext context) {
    final estilo = estiloDeTipo(evento.tipo);
    final base = Theme.of(context).textTheme.labelSmall!.copyWith(color: estilo.texto, fontSize: 10.5, height: 1.2);
    final horario = horarioDelEvento(evento);
    return Container(
      width: double.infinity,
      // Franja izquierda del color fuerte del tipo: el fondo suave solo no se distingue sobre el del día.
      decoration: BoxDecoration(
        color: estilo.fondo,
        border: Border(left: BorderSide(color: estilo.texto, width: 3)),
      ),
      padding: const EdgeInsets.symmetric(horizontal: 4, vertical: 3),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        mainAxisSize: MainAxisSize.min,
        children: [
          Text(
            evento.esMio ? textoEventoPropio(evento) : evento.persona,
            maxLines: 1,
            overflow: TextOverflow.ellipsis,
            style: base.copyWith(fontWeight: evento.esMio ? FontWeight.w800 : FontWeight.w600),
          ),
          if (detallada)
            Text(
              horario == null ? estilo.etiqueta : '${estilo.etiqueta} · $horario',
              maxLines: 2,
              overflow: TextOverflow.ellipsis,
              style: base,
            ),
        ],
      ),
    );
  }
}
