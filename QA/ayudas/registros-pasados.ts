// Patrón Ayudante de prueba: siembra en la base de QA hechos YA DECIDIDOS de fechas pasadas (para la planilla).
// La API no deja registrar hechos de más de 60 días atrás ni decidir fuera de su flujo, así que aquí se insertan filas
// directamente con SQL, en la base aislada del proyecto "gestio-qa" (nunca la real; ver auditoria.ts).
// SEGURIDAD: cada valor que entra en una sentencia se valida con una expresión regular estricta antes de usarse.

import { consultarBase } from './auditoria';

/** Cédula como "8-161-2002": solo dígitos y guiones. */
function cedulaSegura(cedula: string): string {
  if (!/^[0-9]+(-[0-9]+)+$/.test(cedula)) throw new Error('Cédula no válida para sembrar datos.');
  return cedula;
}

/** Fecha "AAAA-MM-DD". */
function fechaSegura(fecha: string): string {
  if (!/^\d{4}-\d{2}-\d{2}$/.test(fecha)) throw new Error('Fecha no válida para sembrar datos.');
  return fecha;
}

/** Hora local de Panamá "AAAA-MM-DD HH:MM:SS". */
function fechaHoraSegura(fechaHora: string): string {
  if (!/^\d{4}-\d{2}-\d{2} \d{2}:\d{2}:\d{2}$/.test(fechaHora)) throw new Error('Fecha y hora no válidas para sembrar datos.');
  return fechaHora;
}

/** Dos o más días laborables seguidos entre `desde` y `hasta` (sin fines de semana), como "AAAA-MM-DD". */
function diasLaborablesEntre(desde: string, hasta: string): string[] {
  const dias: string[] = [];
  for (let dia = new Date(`${desde}T12:00:00Z`); dia <= new Date(`${hasta}T12:00:00Z`); dia.setUTCDate(dia.getUTCDate() + 1)) {
    if (dia.getUTCDay() >= 1 && dia.getUTCDay() <= 5) dias.push(dia.toISOString().slice(0, 10));
  }
  return dias;
}

/** Vacaciones aprobadas (con sus unidades de cupo) de `desde` a `hasta`. */
export function sembrarVacacionesAprobadas(cedula: string, desde: string, hasta: string): void {
  const ced = cedulaSegura(cedula);
  const cupos = diasLaborablesEntre(fechaSegura(desde), fechaSegura(hasta))
    .map((dia) => `INSERT INTO cupos_solicitud (solicitud_id, fecha) VALUES (@solicitud, '${dia}');`)
    .join(' ');
  consultarBase(
    `INSERT INTO solicitudes (solicitante_id, departamento_id, tipo, fecha_inicio, fecha_fin, estado, con_goce, enviada_en, creado_en, actualizado_en) ` +
      `SELECT id, departamento_id, 'vacaciones', '${desde}', '${hasta}', 'aprobada', TRUE, UTC_TIMESTAMP(3), UTC_TIMESTAMP(3), UTC_TIMESTAMP(3) FROM usuarios WHERE cedula = '${ced}'; ` +
      `SET @solicitud = LAST_INSERT_ID(); ${cupos}`,
  );
}

/** Ausencia de un día ya decidida como injustificada (descuenta del pago). */
export function sembrarAusenciaInjustificada(cedula: string, dia: string): void {
  const ced = cedulaSegura(cedula);
  const fecha = fechaSegura(dia);
  consultarBase(
    `INSERT INTO incidencias (persona_id, departamento_id, tipo, fecha_inicio, fecha_fin, estado, registrada_por, decidida_por, creado_en, actualizado_en) ` +
      `SELECT id, departamento_id, 'ausencia', '${fecha}', '${fecha}', 'injustificada', id, id, UTC_TIMESTAMP(3), UTC_TIMESTAMP(3) FROM usuarios WHERE cedula = '${ced}'; ` +
      `SET @incidencia = LAST_INSERT_ID(); ` +
      `INSERT INTO dias_incidencia (incidencia_id, persona_id, fecha) SELECT @incidencia, id, '${fecha}' FROM usuarios WHERE cedula = '${ced}';`,
  );
}

/**
 * Horas extra confirmadas de un día laborable, de 17:00 a 20:00 hora de Panamá, con su desglose congelado:
 * 1 h diurna (factor 1.25) y 2 h nocturnas (factor 1.5), como las calcula la API.
 */
export function sembrarHorasExtraConfirmadas(cedula: string, dia: string): void {
  const ced = cedulaSegura(cedula);
  const fecha = fechaSegura(dia);
  const a = (hora: string) => fechaHoraSegura(`${fecha} ${hora}`);
  consultarBase(
    `INSERT INTO horas_extra (persona_id, departamento_id, inicio, fin, estado, creado_en, actualizado_en) ` +
      `SELECT id, departamento_id, '${a('17:00:00')}', '${a('20:00:00')}', 'confirmada', UTC_TIMESTAMP(3), UTC_TIMESTAMP(3) FROM usuarios WHERE cedula = '${ced}'; ` +
      `SET @horas = LAST_INSERT_ID(); ` +
      `INSERT INTO tramos_horas_extra (horas_extra_id, fecha, inicio, fin, horas, periodo, tipo_dia, factor_art33, recargo_dia, excede_tope, factor_total) VALUES ` +
      `(@horas, '${fecha}', '${a('17:00:00')}', '${a('18:00:00')}', 1, 'diurno', 'laborable', 1.25, 0, FALSE, 1.25), ` +
      `(@horas, '${fecha}', '${a('18:00:00')}', '${a('20:00:00')}', 2, 'nocturno', 'laborable', 1.5, 0, FALSE, 1.5);`,
  );
}

/**
 * La planilla exige salario y departamento de TODAS las personas activas (colaboradores, supervisores y RRHH). Las pruebas
 * anteriores crearon personas sin esos datos: se les pone un salario de 600 y el departamento Recursos Humanos para que la quincena se pueda cerrar.
 */
export function completarDatosDePlanillaDeTodos(): void {
  consultarBase(
    `UPDATE usuarios SET salario_mensual = 600 WHERE activo = TRUE AND rol IN ('colaborador', 'supervisor', 'rrhh') AND salario_mensual IS NULL; ` +
      `UPDATE usuarios SET departamento_id = (SELECT id FROM departamentos WHERE nombre = 'Recursos Humanos') ` +
      `WHERE activo = TRUE AND rol IN ('colaborador', 'supervisor', 'rrhh') AND departamento_id IS NULL;`,
  );
}

/** Nombre de departamento que empieza con "=": en el CSV debe salir como celda de texto ('=2+2 Pruebas), nunca como fórmula. */
export const departamentoConFormula = '=2+2 Pruebas';

/** Crea el departamento con nombre de fórmula (texto fijo), su horario base y pone en él a esa persona, con salario, para que salga en el CSV. */
export function sembrarDepartamentoConFormula(cedula: string): void {
  const ced = cedulaSegura(cedula);
  consultarBase(
    `INSERT INTO departamentos (nombre, limite_por_dia, limite_por_hora, creado_en, actualizado_en) VALUES ('=2+2 Pruebas', 1, 1, UTC_TIMESTAMP(3), UTC_TIMESTAMP(3)); ` +
      `SET @dep_formula = LAST_INSERT_ID(); ` +
      `INSERT INTO horarios_base (departamento_id, vigente_desde, dias_laborables, hora_entrada, hora_salida, almuerzo_minutos, creado_en) ` +
      `VALUES (@dep_formula, '2026-01-01', 'lun,mar,mie,jue,vie', '08:00:00', '17:00:00', 60, UTC_TIMESTAMP(3)); ` +
      `UPDATE usuarios SET departamento_id = @dep_formula, salario_mensual = COALESCE(salario_mensual, 600) WHERE cedula = '${ced}' AND activo = TRUE;`,
  );
}

// ---- Hechos para el panel de Gerencia (recorrido 11): fechas de hoy y del mes pasado ----

/** Todos los días (también fines de semana) de `desde` a `hasta`, como "AAAA-MM-DD". */
function todosLosDiasEntre(desde: string, hasta: string): string[] {
  const dias: string[] = [];
  for (let dia = new Date(`${desde}T12:00:00Z`); dia <= new Date(`${hasta}T12:00:00Z`); dia.setUTCDate(dia.getUTCDate() + 1)) {
    dias.push(dia.toISOString().slice(0, 10));
  }
  return dias;
}

/**
 * Vacaciones aprobadas que ocupan cupo TODOS los días del rango (también fines de semana), para que "fuera hoy" salga
 * aunque la prueba corra un sábado o un feriado; las reales solo ocupan días laborables.
 */
export function sembrarVacacionesQueOcupanTodosLosDias(cedula: string, desde: string, hasta: string): void {
  const ced = cedulaSegura(cedula);
  const cupos = todosLosDiasEntre(fechaSegura(desde), fechaSegura(hasta))
    .map((dia) => `INSERT INTO cupos_solicitud (solicitud_id, fecha) VALUES (@solicitud, '${dia}');`)
    .join(' ');
  consultarBase(
    `INSERT INTO solicitudes (solicitante_id, departamento_id, tipo, fecha_inicio, fecha_fin, estado, con_goce, enviada_en, creado_en, actualizado_en) ` +
      `SELECT id, departamento_id, 'vacaciones', '${desde}', '${hasta}', 'aprobada', TRUE, UTC_TIMESTAMP(3), UTC_TIMESTAMP(3), UTC_TIMESTAMP(3) FROM usuarios WHERE cedula = '${ced}'; ` +
      `SET @solicitud = LAST_INSERT_ID(); ${cupos}`,
  );
}

/** El nombre de un tipo de permiso sembrado: solo letras ASCII, números y espacios. */
function nombreDeTipoSeguro(nombre: string): string {
  if (!/^[A-Za-z0-9 ]+$/.test(nombre)) throw new Error('Nombre de tipo de permiso no válido para sembrar datos.');
  return nombre;
}

/** Permiso de día completo aprobado (con un cupo de día completo) de un tipo con nombre propio; el tipo se crea si no existe. */
export function sembrarPermisoDeDiaAprobado(cedula: string, dia: string, nombreDelTipo: string): void {
  const ced = cedulaSegura(cedula);
  const fecha = fechaSegura(dia);
  const tipo = nombreDeTipoSeguro(nombreDelTipo);
  consultarBase(
    `INSERT IGNORE INTO tipos_permiso (nombre, con_goce_por_defecto, activo, creado_en, actualizado_en) VALUES ('${tipo}', TRUE, TRUE, UTC_TIMESTAMP(3), UTC_TIMESTAMP(3)); ` +
      `INSERT INTO solicitudes (solicitante_id, departamento_id, tipo, tipo_permiso_id, fecha_inicio, fecha_fin, estado, con_goce, enviada_en, creado_en, actualizado_en) ` +
      `SELECT u.id, u.departamento_id, 'permiso_dia', t.id, '${fecha}', '${fecha}', 'aprobada', TRUE, UTC_TIMESTAMP(3), UTC_TIMESTAMP(3), UTC_TIMESTAMP(3) ` +
      `FROM usuarios u JOIN tipos_permiso t ON t.nombre = '${tipo}' WHERE u.cedula = '${ced}'; ` +
      `SET @solicitud = LAST_INSERT_ID(); INSERT INTO cupos_solicitud (solicitud_id, fecha, franja_inicio) VALUES (@solicitud, '${fecha}', NULL);`,
  );
}

/** Ausencia de un día ya decidida por RRHH (`justificada` o `injustificada`). */
export function sembrarAusenciaDecidida(cedula: string, dia: string, estado: 'justificada' | 'injustificada'): void {
  const ced = cedulaSegura(cedula);
  const fecha = fechaSegura(dia);
  consultarBase(
    `INSERT INTO incidencias (persona_id, departamento_id, tipo, fecha_inicio, fecha_fin, estado, registrada_por, decidida_por, creado_en, actualizado_en) ` +
      `SELECT id, departamento_id, 'ausencia', '${fecha}', '${fecha}', '${estado}', id, id, UTC_TIMESTAMP(3), UTC_TIMESTAMP(3) FROM usuarios WHERE cedula = '${ced}'; ` +
      `SET @incidencia = LAST_INSERT_ID(); ` +
      `INSERT INTO dias_incidencia (incidencia_id, persona_id, fecha) SELECT @incidencia, id, '${fecha}' FROM usuarios WHERE cedula = '${ced}';`,
  );
}

/** Tardanza ya decidida como injustificada: llegó `minutos` (1–59) después de las 08:00. */
export function sembrarTardanzaDecidida(cedula: string, dia: string, minutos: number): void {
  const ced = cedulaSegura(cedula);
  const fecha = fechaSegura(dia);
  if (!Number.isInteger(minutos) || minutos < 1 || minutos > 59) throw new Error('Minutos de tardanza no válidos para sembrar datos.');
  const llegada = `08:${String(minutos).padStart(2, '0')}:00`;
  consultarBase(
    `INSERT INTO incidencias (persona_id, departamento_id, tipo, fecha_inicio, fecha_fin, hora_inicio, hora_llegada, minutos, estado, registrada_por, decidida_por, creado_en, actualizado_en) ` +
      `SELECT id, departamento_id, 'tardanza', '${fecha}', '${fecha}', '08:00:00', '${llegada}', ${minutos}, 'injustificada', id, id, UTC_TIMESTAMP(3), UTC_TIMESTAMP(3) FROM usuarios WHERE cedula = '${ced}'; ` +
      `SET @incidencia = LAST_INSERT_ID(); ` +
      `INSERT INTO dias_incidencia (incidencia_id, persona_id, fecha) SELECT @incidencia, id, '${fecha}' FROM usuarios WHERE cedula = '${ced}';`,
  );
}
