// Prueba de punta a punta: la consola del navegador no muestra violaciones de la política de
// seguridad (CSP) ni excepciones de JavaScript al cargar el login y el inicio.
// Va en un archivo aparte; corre después del recorrido (01, 02, 03), cuando el admin ya cambió su contraseña.

import { expect, test, type Page } from '@playwright/test';
import { adminContrasenaNueva, adminCorreo } from '../ayudas/entorno';
import { PantallaInicio, PantallaLogin } from '../ayudas/pantallas';

/** Acumula los mensajes de error de consola y las excepciones no atrapadas de la página. */
function vigilarConsola(pagina: Page) {
  const errores: string[] = [];
  pagina.on('console', (mensaje) => {
    if (mensaje.type() === 'error') errores.push(mensaje.text());
  });
  pagina.on('pageerror', (error) => errores.push(`pageerror: ${error.message}`));
  return errores;
}

test('el login y el inicio cargan sin violaciones de CSP ni excepciones', async ({ page }) => {
  const errores = vigilarConsola(page);

  const login = new PantallaLogin(page);
  await login.abrir();
  await login.iniciarSesion(adminCorreo(), adminContrasenaNueva);
  await new PantallaInicio(page).esperarSaludo('Administrador', 'Administrador');

  const violacionesCsp = errores.filter((texto) => /Content Security Policy|Refused to/i.test(texto));
  expect(violacionesCsp, `violaciones de CSP:\n${violacionesCsp.join('\n')}`).toEqual([]);

  // El 401 de /api/auth/yo al abrir sin sesión es normal (la app pregunta si hay sesión); se ignora.
  const inesperados = errores.filter((texto) => !/status of 401/.test(texto));
  expect(inesperados, `errores de consola:\n${inesperados.join('\n')}`).toEqual([]);
});
