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
