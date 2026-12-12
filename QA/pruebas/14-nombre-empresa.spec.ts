// Prueba de punta a punta: el nombre de la empresa que RRHH guarda en Catálogos → Parámetros de planilla sale en la barra superior
// (sin recargar), en el título de la pestaña y en la pantalla de inicio de sesión, y la API lo da sin sesión en GET /api/empresa.
// El escenario se arma por la API. Al final, aunque algo falle, se devuelve el nombre que había (la prueba 10 lo lee en el recibo).

import { expect, request, test, type BrowserContext, type Page } from '@playwright/test';
import { crearUsuario, SesionApi } from '../ayudas/api';
import { rrhhNombreEmpresa as rrhh } from '../ayudas/entorno';
import { PantallaCatalogos, PantallaInicio, PantallaLogin } from '../ayudas/pantallas';
import { texto } from '../ayudas/campos';

test.describe.configure({ mode: 'serial' });

test.describe('Nombre de la empresa en la barra, el inicio de sesión y la pestaña', () => {
  const nombreNuevo = 'Comercial Istmo S.A.';

  let sesionRrhh: SesionApi;
  let contexto: BrowserContext;
  let pagina: Page;
  /** Parámetros de planilla tal como estaban (se devuelven completos al terminar). */
  let parametrosOriginales: Record<string, unknown> | null = null;

  test.beforeAll(async ({ browser }) => {
    const baseURL = test.info().project.use.baseURL!;
    const admin = await SesionApi.admin(baseURL);
    await crearUsuario(admin, rrhh, 'rrhh', null);
    await admin.cerrar();
    sesionRrhh = await SesionApi.persona(baseURL, rrhh);
    // Se guarda antes de cambiar nada; si esto falla, no hay nada que devolver.
    parametrosOriginales = await sesionRrhh.llamar('get', '/api/catalogos/planilla', 200);

    // El navegador usa una sesión propia: la prueba 2 la cierra, y la de la API debe seguir viva para devolver el nombre al final.
    const sesionNavegador = await SesionApi.iniciar(baseURL, rrhh.correo, rrhh.contrasenaNueva);
    if (!sesionNavegador) throw new Error('No se pudo abrir la sesión del navegador de RRHH.');
    contexto = await browser.newContext({ baseURL, storageState: await sesionNavegador.estadoDeNavegador() });
    await sesionNavegador.cerrar();
    pagina = await contexto.newPage();
  });

  test.afterEach(async ({}, testInfo) => {
    if (testInfo.status === testInfo.expectedStatus) return;
    await testInfo.attach('captura-rrhh', { body: await pagina.screenshot(), contentType: 'image/png' });
  });

  test.afterAll(async () => {
    try {
      if (parametrosOriginales) await sesionRrhh.llamar('put', '/api/catalogos/planilla', 200, parametrosOriginales);
    } finally {
      await contexto?.close();
      await sesionRrhh?.cerrar();
    }
  });

  test('RRHH guarda el nombre y la barra y la pestaña cambian sin recargar', async () => {
    await pagina.goto('/');
    const inicio = new PantallaInicio(pagina);
    await inicio.esperarTexto(`Hola, ${rrhh.nombre}`);
    await inicio.irA('Catálogos');

    const catalogos = new PantallaCatalogos(pagina);
    await catalogos.esperarVisible();
    await catalogos.guardarNombreDeLaEmpresa(nombreNuevo);

    await expect(texto(pagina, nombreNuevo)).toBeVisible();
    await expect.poll(() => pagina.title()).toBe(nombreNuevo);
  });

  test('al cerrar sesión, la pantalla de inicio muestra el nombre', async () => {
    await pagina.getByRole('button', { name: 'Cerrar sesión' }).click();
    await expect(pagina.getByRole('button', { name: 'Iniciar sesión' })).toBeVisible();
    await expect(texto(pagina, nombreNuevo)).toBeVisible();
    await expect.poll(() => pagina.title()).toBe(nombreNuevo);
  });

  test('GET /api/empresa responde sin sesión con el nombre', async () => {
    const baseURL = test.info().project.use.baseURL!;
    const sinSesion = await request.newContext({ baseURL });
    try {
      const respuesta = await sinSesion.get('/api/empresa');
      expect(respuesta.status()).toBe(200);
      expect(await respuesta.json()).toEqual({ nombre: nombreNuevo });
    } finally {
      await sinSesion.dispose();
    }
  });

  test('la pantalla de inicio de sesión de una ventana nueva también lo muestra', async ({ browser }) => {
    const baseURL = test.info().project.use.baseURL!;
    const otro = await browser.newContext({ baseURL });
    try {
      const nueva = await otro.newPage();
      await new PantallaLogin(nueva).abrir();
      await expect(texto(nueva, nombreNuevo)).toBeVisible();
      await expect.poll(() => nueva.title()).toBe(nombreNuevo);
    } finally {
      await otro.close();
    }
  });
});
