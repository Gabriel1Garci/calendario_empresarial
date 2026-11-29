// Patrón Ayudante de prueba: fechas para los recorridos de solicitudes (días laborables lejos en el futuro).
// Solo conoce los feriados fijos de Panamá (§6.4): en la base de QA solo están precargados esos (el Carnaval de la prueba 04
// es de 2026 y queda desactivado). Si algún día se precargan feriados movibles, D podría caer en uno y la API rechazaría el permiso.

/** Feriados fijos de Panamá como "MM-DD". */
const feriadosFijos = new Set(['01-01', '01-09', '05-01', '11-03', '11-05', '11-10', '11-28', '12-08', '12-20', '12-25']);

function esDiaLaborable(fecha: Date): boolean {
  const diaSemana = fecha.getDay();
  const mesDia = `${String(fecha.getMonth() + 1).padStart(2, '0')}-${String(fecha.getDate()).padStart(2, '0')}`;
  return diaSemana >= 1 && diaSemana <= 5 && !feriadosFijos.has(mesDia);
}

/** Primer día de lunes a viernes, no feriado fijo, a partir de hoy + `desdeDias`. */
export function proximoDiaLaborable(desdeDias: number): Date {
  const fecha = new Date();
  fecha.setHours(12, 0, 0, 0);
  fecha.setDate(fecha.getDate() + desdeDias);
  while (!esDiaLaborable(fecha)) fecha.setDate(fecha.getDate() + 1);
  return fecha;
}

/** Siguiente día laborable después de `fecha` (la fecha recibida no se modifica). */
export function diaLaborableDespuesDe(fecha: Date): Date {
  const siguiente = new Date(fecha);
  do {
    siguiente.setDate(siguiente.getDate() + 1);
  } while (!esDiaLaborable(siguiente));
  return siguiente;
}

/** "DD/MM/AAAA", como la app muestra las fechas. */
export function formatoDDMMAAAA(fecha: Date): string {
  const dia = String(fecha.getDate()).padStart(2, '0');
  const mes = String(fecha.getMonth() + 1).padStart(2, '0');
  return `${dia}/${mes}/${fecha.getFullYear()}`;
}

/** Hoy menos `dias` (al mediodía, como el resto de las fechas de prueba). */
export function haceDias(dias: number): Date {
  const fecha = new Date();
  fecha.setHours(12, 0, 0, 0);
  fecha.setDate(fecha.getDate() - dias);
  return fecha;
}

/** Rango de vacaciones de `diasCalendario` días (inicio y fin incluidos) que empieza y termina en día laborable, lejos en el futuro. */
export function rangoDeVacaciones(diasCalendario: number, desdeDias: number): { inicio: Date; fin: Date } {
  let inicio = proximoDiaLaborable(desdeDias);
  for (;;) {
    const fin = new Date(inicio);
    fin.setDate(fin.getDate() + diasCalendario - 1);
    if (esDiaLaborable(fin)) return { inicio, fin };
    inicio = diaLaborableDespuesDe(inicio);
  }
}
