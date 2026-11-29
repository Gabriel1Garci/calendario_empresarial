// Función pura: arma la línea de fecha del encabezado de Inicio ("PANAMÁ, SÁBADO 28 DE NOVIEMBRE DE 2026").
// Panamá es UTC−5 fijo, sin horario de verano; no usa `intl` para no depender de datos de idioma.

const _diasDeLaSemana = ['lunes', 'martes', 'miércoles', 'jueves', 'viernes', 'sábado', 'domingo'];

const _meses = [
  'enero',
  'febrero',
  'marzo',
  'abril',
  'mayo',
  'junio',
  'julio',
  'agosto',
  'septiembre',
  'octubre',
  'noviembre',
  'diciembre',
];

/// `ahoraUtc` es un instante en UTC; el día que se muestra es el de Panamá.
String encabezadoDeFecha(DateTime ahoraUtc) {
  final panama = ahoraUtc.toUtc().subtract(const Duration(hours: 5));
  final dia = _diasDeLaSemana[panama.weekday - 1];
  final mes = _meses[panama.month - 1];
  return 'Panamá, $dia ${panama.day} de $mes de ${panama.year}'.toUpperCase();
}
