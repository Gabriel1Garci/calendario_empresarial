// Widget de presentación (diálogo informativo): la lista completa de quién está fuera un día, con tipo, horario,
// motivo (solo si la API lo envía) y, al ver toda la empresa, el departamento. Se cierra con Cerrar o con Escape
// y se desplaza si hay muchas personas.

import 'package:material_ui/material_ui.dart';

import '../tema/tema.dart';
import 'calendario_api.dart';
import 'estilo_evento.dart';
import 'etiqueta_dia.dart';
import 'etiqueta_evento.dart';

class DialogoDia extends StatelessWidget {
  final DateTime dia;
  final CalendarioEquipo calendario;

  const DialogoDia({super.key, required this.dia, required this.calendario});

  @override
  Widget build(BuildContext context) {
    final eventos = calendario.eventosDe(dia);
    final feriado = calendario.feriados[dia];
    final verDepartamento = calendario.departamento == null;
    return AlertDialog(
      title: Text('${diaYMes(dia)} de ${dia.year}'),
      scrollable: true,
      content: SizedBox(
        width: 420,
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            if (feriado != null)
              Padding(
                padding: const EdgeInsets.only(bottom: 12),
                child: Text(
                  'Feriado: $feriado',
                  style: TextStyle(color: colorAdvertenciaOscuro, fontWeight: FontWeight.w700),
                ),
              ),
            Text(conMayuscula(textoPersonasFuera(personasFuera(eventos)))),
            const SizedBox(height: 8),
            for (final evento in eventos) _FilaEvento(evento: evento, verDepartamento: verDepartamento),
          ],
        ),
      ),
      actions: [TextButton(onPressed: () => Navigator.of(context).pop(), child: const Text('Cerrar'))],
    );
  }
}

/// Una persona fuera: nombre, qué tipo es (con horario) y, si llegan, el motivo y el departamento.
class _FilaEvento extends StatelessWidget {
  final EventoCalendario evento;
  final bool verDepartamento;

  const _FilaEvento({required this.evento, required this.verDepartamento});

  @override
  Widget build(BuildContext context) {
    final estilo = estiloDeTipo(evento.tipo);
    final horario = horarioDelEvento(evento);
    final secundario = Theme.of(context).textTheme.bodySmall!.copyWith(color: colorNeutroOscuro);
    return Container(
      margin: const EdgeInsets.only(top: 8),
      padding: const EdgeInsets.all(10),
      color: estilo.fondo,
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Icon(estilo.icono, size: 18, color: estilo.texto),
          const SizedBox(width: 10),
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(
                  evento.persona,
                  maxLines: 2,
                  overflow: TextOverflow.ellipsis,
                  style: Theme.of(context).textTheme.bodyMedium!
                      .copyWith(color: estilo.texto, fontWeight: FontWeight.w700),
                ),
                Text(horario == null ? estilo.etiqueta : '${estilo.etiqueta} · $horario', style: secundario),
                if (evento.tipoPermiso != null || evento.motivo != null)
                  Text(
                    'Motivo: ${evento.tipoPermiso ?? evento.motivo}',
                    maxLines: 2,
                    overflow: TextOverflow.ellipsis,
                    style: secundario,
                  ),
                if (verDepartamento)
                  Text(evento.departamento, maxLines: 2, overflow: TextOverflow.ellipsis, style: secundario),
              ],
            ),
          ),
        ],
      ),
    );
  }
}
