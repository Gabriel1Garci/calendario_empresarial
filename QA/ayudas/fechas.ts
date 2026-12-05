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

/** Los últimos `cantidad` días laborables anteriores a hoy (de lunes a viernes, sin feriados fijos), del más reciente al más antiguo. */
export function ultimosDiasLaborablesPasados(cantidad: number): Date[] {
  const dias: Date[] = [];
  const fecha = new Date();
  fecha.setHours(12, 0, 0, 0);
  while (dias.length < cantidad) {
    fecha.setDate(fecha.getDate() - 1);
    if (esDiaLaborable(fecha)) dias.push(new Date(fecha));
  }
  return dias;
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

/** "AAAA-MM-DD", como la API recibe y entrega las fechas. */
export function formatoAAAAMMDD(fecha: Date): string {
  return `${fecha.getFullYear()}-${String(fecha.getMonth() + 1).padStart(2, '0')}-${String(fecha.getDate()).padStart(2, '0')}`;
}

/** `fecha` más `dias` (puede ser negativo); la fecha recibida no se modifica. */
export function sumarDias(fecha: Date, dias: number): Date {
  const resultado = new Date(fecha);
  resultado.setDate(resultado.getDate() + dias);
  return resultado;
}

const nombresDeMes = ['enero', 'febrero', 'marzo', 'abril', 'mayo', 'junio', 'julio', 'agosto', 'septiembre', 'octubre', 'noviembre', 'diciembre'];

/** "marzo": el mes en minúscula, como lo dicen las etiquetas de los días del calendario. */
export function nombreDelMes(fecha: Date): string {
  return nombresDeMes[fecha.getMonth()];
}

/** "Marzo 2027": el título del mes en el calendario. */
export function tituloDelMes(fecha: Date): string {
  const nombre = nombreDelMes(fecha);
  return `${nombre[0].toUpperCase()}${nombre.slice(1)} ${fecha.getFullYear()}`;
}

/** Cuántos meses hay de `desde` a `hasta` (negativo si `hasta` es anterior). */
export function mesesEntre(desde: Date, hasta: Date): number {
  return (hasta.getFullYear() - desde.getFullYear()) * 12 + (hasta.getMonth() - desde.getMonth());
}

/** Primer día con ese día de la semana (0 domingo ... 6 sábado) entre `inicio` y `fin`, ambos incluidos; null si ninguno. */
export function primerDiaDeLaSemana(diaSemana: number, inicio: Date, fin: Date): Date | null {
  for (let fecha = new Date(inicio); fecha <= fin; fecha = sumarDias(fecha, 1)) {
    if (fecha.getDay() === diaSemana) return fecha;
  }
  return null;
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

/** Hoy en Panamá (UTC−5, la hora que usa la API) como "AAAA-MM-DD"; puede diferir del día local si la prueba corre en otra zona. */
export function hoyEnPanama(): string {
  return new Intl.DateTimeFormat('en-CA', { timeZone: 'America/Panama', year: 'numeric', month: '2-digit', day: '2-digit' }).format(new Date());
}

/** "AAAA-MM-DD" más `dias` (puede ser negativo). */
export function sumarDiasATexto(fecha: string, dias: number): string {
  const resultado = new Date(`${fecha}T12:00:00Z`);
  resultado.setUTCDate(resultado.getUTCDate() + dias);
  return resultado.toISOString().slice(0, 10);
}

/** El mes anterior al de hoy (Panamá): año, número de mes (1–12) y su nombre como lo muestra el desplegable ("Noviembre"). */
export function mesPasadoDePanama(): { anio: number; mes: number; nombre: string } {
  const [anioHoy, mesHoy] = hoyEnPanama().split('-').map(Number);
  const anio = mesHoy === 1 ? anioHoy - 1 : anioHoy;
  const mes = mesHoy === 1 ? 12 : mesHoy - 1;
  const nombre = nombresDeMes[mes - 1];
  return { anio, mes, nombre: `${nombre[0].toUpperCase()}${nombre.slice(1)}` };
}

/** Un día (1–28, existe en todos los meses) de ese mes como "AAAA-MM-DD". */
export function diaDeMes(periodo: { anio: number; mes: number }, dia: number): string {
  return `${periodo.anio}-${String(periodo.mes).padStart(2, '0')}-${String(dia).padStart(2, '0')}`;
}
