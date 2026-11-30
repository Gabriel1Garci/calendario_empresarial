// Patrón Funciones puras: los textos que describen un día (para lectores de pantalla y para el diálogo).
// Sin widgets, para probarlos con una tabla de casos.

import 'calendario_api.dart';
import 'estilo_evento.dart';
import 'etiqueta_evento.dart';
import 'fechas_calendario.dart';

/// Tipos que dejan a la persona fuera todo el día o parte de él; una tardanza o unas horas extra no.
const _tiposQueSacanDeLaOficina = {'vacaciones', 'permiso_dia', 'permiso_horas', 'ausencia'};

/// Cuántas personas distintas están fuera (una persona con vacaciones y un permiso cuenta una vez).
int personasFuera(List<EventoCalendario> eventos) => {
  for (final e in eventos)
    if (_tiposQueSacanDeLaOficina.contains(e.tipo)) e.personaId,
}.length;

/// Los eventos propios primero y los demás en su orden original (así lo propio nunca queda en "+N más").
List<EventoCalendario> eventosPropiosPrimero(List<EventoCalendario> eventos) => [
  ...eventos.where((e) => e.esMio),
  ...eventos.where((e) => !e.esMio),
];

/// "2 de marzo": el día y el mes en minúscula.
String diaYMes(DateTime dia) => '${dia.day} de ${tituloDeMes(dia).split(' ').first.toLowerCase()}';

/// "nadie fuera", "1 persona fuera" o "3 personas fuera".
String textoPersonasFuera(int personas) => switch (personas) {
  0 => 'nadie fuera',
  1 => '1 persona fuera',
  _ => '$personas personas fuera',
};

/// La misma frase con la primera letra en mayúscula ("Nadie fuera"), para usarla sola en un renglón.
String conMayuscula(String texto) => texto.isEmpty ? texto : texto[0].toUpperCase() + texto.substring(1);

/// "Mi permiso 09:00 – 11:00" o "Ana Ruiz, Permiso 09:00 – 11:00": una persona fuera, dicha en una frase.
String _descripcionDelEvento(EventoCalendario evento) {
  final horario = horarioDelEvento(evento);
  final sufijo = horario == null ? '' : ' $horario';
  if (evento.esMio) return '${textoEventoPropio(evento)}$sufijo';
  return '${evento.persona}, ${estiloDeTipo(evento.tipo).etiqueta}$sufijo';
}

/// Etiqueta accesible del botón de un día: "2 de marzo, 3 personas fuera, feriado: X, cupo lleno".
/// Con `detallada` (la semana) agrega quiénes y a qué horas: "2 de marzo, 1 persona fuera: Ana Ruiz, Permiso 09:00 – 11:00".
String etiquetaDelDia(DateTime dia, CalendarioEquipo calendario, {bool detallada = false}) {
  final eventos = eventosPropiosPrimero(calendario.eventosDe(dia));
  final feriado = calendario.feriados[dia];
  final lleno = calendario.dias[dia]?.lleno ?? false;
  final quienes = detallada && eventos.isNotEmpty ? ': ${eventos.map(_descripcionDelEvento).join('; ')}' : '';
  return [
    diaYMes(dia),
    '${textoPersonasFuera(personasFuera(eventos))}$quienes',
    if (feriado != null) 'feriado: $feriado',
    if (lleno) 'cupo lleno',
  ].join(', ');
}
