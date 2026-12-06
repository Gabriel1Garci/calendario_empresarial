// Patrón Objeto de página (Page Object): datos de la pila de QA que entrega correr.ps1 por variables de entorno.
// Nunca se escriben contraseñas del admin en el código: salen del entorno de cada corrida.

function leerVariable(nombre: string): string {
  const valor = process.env[nombre];
  if (!valor) throw new Error(`Falta la variable ${nombre}. Las pruebas se corren con QA/correr.ps1.`);
  return valor;
}

export const adminCorreo = () => leerVariable('QA_ADMIN_CORREO');
export const adminContrasenaInicial = () => leerVariable('QA_ADMIN_CONTRASENA');

/** Contraseña definitiva que el admin pone en el primer ingreso (solo existe en la base de QA). */
export const adminContrasenaNueva = 'AdminQa1234567';

/** Datos fijos del colaborador de prueba (solo existe en la base de datos de QA). */
export const colaborador = {
  nombre: 'Carla',
  apellido: 'Prueba',
  cedula: '8-123-4567',
  correo: 'carla.prueba@gestio.test',
  contrasenaInicial: 'Inicial12345',
  contrasenaNueva: 'Definitiva12345',
  /** La que RRHH le asigna cuando la olvida. */
  contrasenaTemporal: 'TemporalColab12345',
};

/** Datos fijos de la persona de RRHH de prueba (solo existe en la base de datos de QA). */
export const rrhh = {
  nombre: 'Rosa',
  apellido: 'Recursos',
  cedula: '8-765-4321',
  correo: 'rosa.recursos@gestio.test',
  contrasenaInicial: 'InicialRrhh12345',
  contrasenaNueva: 'DefinitivaRrhh12345',
  /** La que el Admin le asigna cuando la olvida. */
  contrasenaTemporal: 'TemporalRrhh12345',
};

/** Persona de RRHH que usa el recorrido de organización (la crea el admin; solo existe en la base de QA). */
export const rrhhOrganizacion = {
  nombre: 'Olga',
  apellido: 'Organiza',
  cedula: '8-111-2222',
  correo: 'olga.organiza@gestio.test',
  contrasenaInicial: 'InicialOlga12345',
  contrasenaNueva: 'DefinitivaOlga12345',
};

/** Supervisor que el recorrido de organización ubica en Ventas y luego asigna como su supervisor. */
export const supervisorVentas = {
  nombre: 'Sergio',
  apellido: 'Supervisa',
  cedula: '8-333-4444',
  correo: 'sergio.supervisa@gestio.test',
  contrasenaInicial: 'InicialSergio12345',
  contrasenaNueva: 'DefinitivaSergio12345',
};

/** Persona de RRHH que usa el recorrido de solicitudes y cupos (solo existe en la base de QA). */
export const rrhhSolicitudes = {
  nombre: 'Raúl',
  apellido: 'Revisa',
  cedula: '8-555-6666',
  correo: 'raul.revisa@gestio.test',
  contrasenaInicial: 'InicialRaul12345',
  contrasenaNueva: 'DefinitivaRaul12345',
};

/** Supervisora del departamento Operaciones. */
export const supervisoraOperaciones = {
  nombre: 'Sonia',
  apellido: 'Supervisora',
  cedula: '8-777-8888',
  correo: 'sonia.supervisora@gestio.test',
  contrasenaInicial: 'InicialSonia12345',
  contrasenaNueva: 'DefinitivaSonia12345',
};

/** Colaboradora que pide vacaciones el día D. */
export const colaboradoraAna = {
  nombre: 'Ana',
  apellido: 'Alvarado',
  cedula: '8-999-1010',
  correo: 'ana.alvarado@gestio.test',
  contrasenaInicial: 'InicialAna12345',
  contrasenaNueva: 'DefinitivaAna12345',
};

/** Colaborador que pide un permiso de día el mismo día D. */
export const colaboradorBeto = {
  nombre: 'Beto',
  apellido: 'Benítez',
  cedula: '8-121-3434',
  correo: 'beto.benitez@gestio.test',
  contrasenaInicial: 'InicialBeto12345',
  contrasenaNueva: 'DefinitivaBeto12345',
};

/** Persona de RRHH del recorrido del saldo de vacaciones (solo existe en la base de QA). */
export const rrhhSaldo = {
  nombre: 'Rita',
  apellido: 'Registra',
  cedula: '8-212-3131',
  correo: 'rita.registra@gestio.test',
  contrasenaInicial: 'InicialRita12345',
  contrasenaNueva: 'DefinitivaRita12345',
};

/** Supervisora del departamento Bodega. */
export const supervisoraBodega = {
  nombre: 'Berta',
  apellido: 'Bodeguera',
  cedula: '8-414-5151',
  correo: 'berta.bodeguera@gestio.test',
  contrasenaInicial: 'InicialBerta12345',
  contrasenaNueva: 'DefinitivaBerta12345',
};

/** Colaborador que entra sin fecha de ingreso y pide 15 días de vacaciones. */
export const colaboradorLeo = {
  nombre: 'Leo',
  apellido: 'Lopez',
  cedula: '8-616-7171',
  correo: 'leo.lopez@gestio.test',
  contrasenaInicial: 'InicialLeo12345',
  contrasenaNueva: 'DefinitivaLeo12345',
};

/** Persona de RRHH que gestiona usuarios en el recorrido 07 (solo existe en la base de QA). */
export const rrhhNora = {
  nombre: 'Nora',
  apellido: 'Navarro',
  cedula: '8-818-9191',
  correo: 'nora.navarro@gestio.test',
  contrasenaInicial: 'InicialNora12345',
  contrasenaNueva: 'DefinitivaNora12345',
};

/** Otra persona de RRHH: Nora la edita, pero no le pone contraseña ni le cambia el rol. */
export const rrhhNoel = {
  nombre: 'Noel',
  apellido: 'Noriega',
  cedula: '8-828-9292',
  correo: 'noel.noriega@gestio.test',
  contrasenaInicial: 'InicialNoel12345',
};

/** Colaboradora que crea y gestiona Nora. */
export const colaboradoraDora = {
  nombre: 'Dora',
  apellido: 'Duarte',
  cedula: '8-838-9393',
  correo: 'dora.duarte@gestio.test',
  contrasenaInicial: 'InicialDora12345',
  contrasenaNueva: 'DefinitivaDora12345',
  contrasenaTemporal: 'TemporalDora12345',
};

/** Arma una persona del recorrido 08; `clave` (sin tildes) va en las contraseñas. */
function personaDelCalendario(nombre: string, apellido: string, clave: string, cedula: string, correoLocal: string) {
  return { nombre, apellido, cedula, correo: `${correoLocal}@gestio.test`, contrasenaInicial: `Inicial${clave}12345`, contrasenaNueva: `Definitiva${clave}12345` };
}

/** Personas del recorrido del calendario (08): solo existen en la base de QA. */
export const personasCalendario = {
  rrhh: personaDelCalendario('Rubén', 'Rojas', 'Ruben', '8-141-2001', 'ruben.rojas'),
  supervisora: personaDelCalendario('Silvia', 'Soto', 'Silvia', '8-141-2002', 'silvia.soto'),
  /** Pide vacaciones con un fin de semana en medio. */
  camila: personaDelCalendario('Camila', 'Cruz', 'Camila', '8-141-2003', 'camila.cruz'),
  /** El compañero que mira el calendario: ve Permiso, nunca el motivo. */
  dario: personaDelCalendario('Darío', 'Díaz', 'Dario', '8-141-2004', 'dario.diaz'),
  /** Pide un permiso por horas con motivo "Incapacidad CSS". */
  elena: personaDelCalendario('Elena', 'Estrada', 'Elena', '8-141-2005', 'elena.estrada'),
  /** Trabaja en otro departamento: no debe ver nada de Logística. */
  fabio: personaDelCalendario('Fabio', 'Fuentes', 'Fabio', '8-141-2006', 'fabio.fuentes'),
  gerencia: personaDelCalendario('Gloria', 'Gómez', 'Gloria', '8-141-2007', 'gloria.gomez'),
};

/** Departamentos que crea el recorrido del calendario. */
export const departamentosCalendario = { logistica: 'Logística', soporte: 'Soporte técnico', administracion: 'Administración' };

/** Personas del recorrido de ausencias, tardanzas y horas extra (09): solo existen en la base de QA. */
export const personasIncidencias = {
  rrhh: personaDelCalendario('Hilda', 'Herrera', 'Hilda', '8-151-2001', 'hilda.herrera'),
  supervisora: personaDelCalendario('Samanta', 'Salas', 'Samanta', '8-151-2002', 'samanta.salas'),
  /** Registra la ausencia y las horas extra; RRHH le registra la tardanza. */
  paola: personaDelCalendario('Paola', 'Pineda', 'Paola', '8-151-2003', 'paola.pineda'),
  /** El compañero: ve Ausencia sin motivo, y ni tardanza ni horas extra. */
  mauro: personaDelCalendario('Mauro', 'Mora', 'Mauro', '8-151-2004', 'mauro.mora'),
  gerencia: personaDelCalendario('Gonzalo', 'Guerra', 'Gonzalo', '8-151-2005', 'gonzalo.guerra'),
};

/** Departamento que crea el recorrido 09. */
export const departamentoIncidencias = 'Mantenimiento';

/** Personas del recorrido de planilla (10): solo existen en la base de QA. */
export const personasPlanilla = {
  rrhh: personaDelCalendario('Pilar', 'Pardo', 'Pilar', '8-161-2001', 'pilar.pardo'),
  /** Con salario 880 y registros decididos en octubre de 2026: vacaciones, ausencia y horas extra. */
  marta: personaDelCalendario('Marta', 'Mejía', 'Marta', '8-161-2002', 'marta.mejia'),
  gerencia: personaDelCalendario('Gael', 'Gil', 'Gael', '8-161-2003', 'gael.gil'),
};

/** Departamento que crea el recorrido 10. */
export const departamentoPlanilla = 'Finanzas';

/** Personas del recorrido del panel de Gerencia (11): solo existen en la base de QA. */
export const personasGerencia = {
  rrhh: personaDelCalendario('Renata', 'Ríos', 'Renata', '8-171-2001', 'renata.rios'),
  gerencia: personaDelCalendario('Gustavo', 'Gaitán', 'Gustavo', '8-171-2002', 'gustavo.gaitan'),
  /** Departamento Panel Alfa: tiene vacaciones aprobadas que incluyen hoy y, el mes pasado, una ausencia y una tardanza. */
  alicia: personaDelCalendario('Alicia', 'Arias', 'Alicia', '8-171-2003', 'alicia.arias'),
  /** Departamento Panel Beta: permiso de día aprobado hoy (de un tipo con nombre propio) y otro el mes pasado. */
  bruno: personaDelCalendario('Bruno', 'Bravo', 'Bruno', '8-171-2004', 'bruno.bravo'),
  /** Departamento Panel Alfa: ausencia validada por RRHH hoy. */
  dina: personaDelCalendario('Dina', 'Delgado', 'Dina', '8-171-2005', 'dina.delgado'),
};

/** Departamentos que crea el recorrido 11. */
export const departamentosGerencia = { alfa: 'Panel Alfa', beta: 'Panel Beta' };

/** Tipo de permiso con nombre propio que se siembra para probar que Gerencia nunca lo ve (sin tildes: viaja por la línea de comandos). */
export const tipoDePermisoReservado = 'Permiso Panel Reservado';

/** Personas del recorrido de la auditoría (12): solo existen en la base de QA. */
export const personasAuditoria = {
  rrhh: personaDelCalendario('Valeria', 'Vega', 'Valeria', '8-181-2001', 'valeria.vega'),
  gerencia: personaDelCalendario('Hugo', 'Hurtado', 'Hugo', '8-181-2002', 'hugo.hurtado'),
  /** Pide unas vacaciones y las cancela: deja eventos de solicitud con valor anterior y nuevo. */
  cora: personaDelCalendario('Cora', 'Campos', 'Cora', '8-181-2003', 'cora.campos'),
};

/** Departamento que crea el recorrido 12. */
export const departamentoAuditoria = 'Archivo Central';

/** Personas del recorrido de ajustes (13): solo existen en la base de QA. */
export const personasAjustes = {
  rrhh: personaDelCalendario('Teodora', 'Toledo', 'Teodora', '8-191-2001', 'teodora.toledo'),
  /** La crea RRHH; el Admin le asigna una contraseña temporal. */
  supervisor: { ...personaDelCalendario('Tomás', 'Tapia', 'Tomas', '8-191-2002', 'tomas.tapia'), contrasenaTemporal: 'TemporalTomas12345' },
  /** Pide un permiso por horas de varios días. */
  colaboradora: personaDelCalendario('Úrsula', 'Uribe', 'Ursula', '8-191-2003', 'ursula.uribe'),
};

/** Departamento que crea el recorrido 13. */
export const departamentoAjustes = 'Ajustes';

/** Persona de RRHH del recorrido del nombre de la empresa (14): solo existe en la base de QA. */
export const rrhhNombreEmpresa = personaDelCalendario('Nora', 'Negocios', 'Nora', '8-201-2001', 'nora.negocios');
