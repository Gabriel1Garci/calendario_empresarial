// Patrón Función pura: el período que propone la pestaña Quincenas, sin leer el reloj (se le pasa la fecha de hoy).

/// Una quincena de planilla: año, mes y mitad (`primera` o `segunda`).
typedef PeriodoQuincena = ({int anio, int mes, String mitad});

/// La última quincena que ya terminó: hasta el día 15 es la 2.ª del mes anterior; desde el 16, la 1.ª de este mes.
PeriodoQuincena ultimaQuincenaTerminada(DateTime hoy) {
  if (hoy.day > 15) return (anio: hoy.year, mes: hoy.month, mitad: 'primera');
  final enero = hoy.month == 1;
  return (anio: enero ? hoy.year - 1 : hoy.year, mes: enero ? 12 : hoy.month - 1, mitad: 'segunda');
}
