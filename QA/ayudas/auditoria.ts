// Patrón Objeto de página (Page Object): consulta la tabla `auditoria` de la base de datos de QA
// con `docker compose exec`, para comprobar que cada acción importante quedó registrada.

import { execFileSync } from 'node:child_process';
import path from 'node:path';

/** Devuelve las acciones registradas en la auditoría, en orden. La contraseña nunca se imprime. */
export function accionesAuditadas(): string[] {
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
      'SELECT accion FROM auditoria ORDER BY id',
    ],
    { encoding: 'utf8', cwd: raiz, env: { ...process.env, MYSQL_PWD: clave } },
  );
  return salida.split(/\r?\n/).map((linea) => linea.trim()).filter(Boolean);
}
