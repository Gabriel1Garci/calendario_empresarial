// Patrón Objeto de página (Page Object): consulta la tabla `auditoria` de la base de datos de QA
// con `docker compose exec`, para comprobar que cada acción importante quedó registrada.

import { execFileSync } from 'node:child_process';
import path from 'node:path';

/** Corre una sentencia SQL en la base de QA (solo de QA: la pila es aislada) y devuelve la primera columna de sus filas. La contraseña nunca se imprime. */
export function consultarBase(consulta: string): string[] {
  const raiz = path.resolve(__dirname, '..', '..');
  const clave = process.env.QA_MARIADB_ROOT_PASSWORD;
  const archivoEntorno = process.env.QA_ARCHIVO_ENTORNO;
  if (!clave || !archivoEntorno) throw new Error('Faltan variables de QA. Corre las pruebas con QA/correr.ps1.');
  const proyecto = process.env.QA_PROYECTO_COMPOSE ?? 'gestio-qa';
  const salida = execFileSync(
    'docker',
    [
      'compose', '-p', proyecto, '--env-file', archivoEntorno,
      '-f', path.join(raiz, 'docker-compose.yml'), '-f', path.join(raiz, 'QA', 'docker-compose.qa.yml'),
      // "-e MYSQL_PWD" (sin valor) pasa la clave desde el entorno: no aparece en los argumentos.
      'exec', '-T', '-e', 'MYSQL_PWD', 'mariadb', 'mariadb', '-uroot', 'gestion', '-N', '-e',
      consulta,
    ],
    { encoding: 'utf8', cwd: raiz, env: { ...process.env, MYSQL_PWD: clave } },
  );
  return salida.split(/\r?\n/).map((linea) => linea.trim()).filter(Boolean);
}

/** Devuelve las acciones registradas en la auditoría, en orden. */
export function accionesAuditadas(): string[] {
  return consultarBase('SELECT accion FROM auditoria ORDER BY id');
}

/** El correo va dentro de la consulta: solo se aceptan los caracteres de un correo de prueba. */
function correoSeguro(correo: string): string {
  if (!/^[a-z0-9.@_-]+$/.test(correo)) throw new Error('Correo no válido para consultar la auditoría.');
  return correo;
}

/** Acciones que esa persona hizo (la columna `usuario_id` de la auditoría), en orden. */
export function accionesHechasPor(correo: string): string[] {
  return consultarBase(
    `SELECT a.accion FROM auditoria a JOIN usuarios u ON u.id = a.usuario_id WHERE u.correo = '${correoSeguro(correo)}' ORDER BY a.id`,
  );
}

/** Acciones que otra persona hizo en nombre de esa persona (la columna `en_nombre_de`), en orden. */
export function accionesEnNombreDe(correo: string): string[] {
  return consultarBase(
    `SELECT a.accion FROM auditoria a JOIN usuarios u ON u.id = a.en_nombre_de WHERE u.correo = '${correoSeguro(correo)}' ORDER BY a.id`,
  );
}
