// Patrón Funciones puras (utilidades sin estado): cálculos de fechas del calendario que no dependen de widgets.
// Las fechas van siempre sin hora y los días se suman con `DateTime(a, m, d + n)`, nunca con `Duration`,
// porque un cambio de horario podría correr el día.

/// Nombres de los meses con inicial mayúscula (enero = posición 0); los usan el calendario, la planilla y el panel de Gerencia.
const nombresDeMes = [
  'Enero',
  'Febrero',
  'Marzo',
  'Abril',
  'Mayo',
  'Junio',
  'Julio',
  'Agosto',
  'Septiembre',
  'Octubre',
  'Noviembre',
  'Diciembre',
];

const _mesesCortos = ['ene', 'feb', 'mar', 'abr', 'may', 'jun', 'jul', 'ago', 'sep', 'oct', 'nov', 'dic'];

/// La misma fecha local sin hora: la clave con la que se buscan días en los mapas del calendario.
DateTime soloFecha(DateTime fecha) => DateTime(fecha.year, fecha.month, fecha.day);

/// Lugar del día en la semana que empieza en domingo (domingo 0 ... sábado 6).
int _posicionEnSemana(DateTime fecha) => fecha.weekday % 7;

/// Los días del mes en semanas completas, de domingo a sábado (incluye días del mes anterior y siguiente).
List<DateTime> diasDelMes(DateTime mes) {
  final inicio = DateTime(mes.year, mes.month, 1 - _posicionEnSemana(DateTime(mes.year, mes.month, 1)));
  final ultimo = DateTime(mes.year, mes.month + 1, 0);
  final total = (_posicionEnSemana(DateTime(mes.year, mes.month, 1)) + ultimo.day + 6) ~/ 7 * 7;
  return [for (var i = 0; i < total; i++) DateTime(inicio.year, inicio.month, inicio.day + i)];
}

/// Los siete días (domingo a sábado) de la semana que contiene a `dia`.
List<DateTime> diasDeLaSemana(DateTime dia) {
  final domingo = DateTime(dia.year, dia.month, dia.day - _posicionEnSemana(dia));
  return [for (var i = 0; i < 7; i++) DateTime(domingo.year, domingo.month, domingo.day + i)];
}

/// El día 1 del mes siguiente (aunque se reciba un 31).
DateTime mesSiguiente(DateTime fecha) => DateTime(fecha.year, fecha.month + 1, 1);

/// El día 1 del mes anterior (aunque se reciba un 31).
DateTime mesAnterior(DateTime fecha) => DateTime(fecha.year, fecha.month - 1, 1);

/// Título del mes, como *Marzo 2027*.
String tituloDeMes(DateTime mes) => '${nombresDeMes[mes.month - 1]} ${mes.year}';

/// Título de la semana: *7 – 13 mar 2027*, *28 feb – 6 mar 2027* o *27 dic 2026 – 2 ene 2027*.
String tituloDeSemana(DateTime dia) {
  final semana = diasDeLaSemana(dia);
  final primero = semana.first;
  final ultimo = semana.last;
  final mesUltimo = _mesesCortos[ultimo.month - 1];
  if (primero.year != ultimo.year) {
    return '${primero.day} ${_mesesCortos[primero.month - 1]} ${primero.year} – ${ultimo.day} $mesUltimo ${ultimo.year}';
  }
  if (primero.month != ultimo.month) {
    return '${primero.day} ${_mesesCortos[primero.month - 1]} – ${ultimo.day} $mesUltimo ${ultimo.year}';
  }
  return '${primero.day} – ${ultimo.day} $mesUltimo ${ultimo.year}';
}
