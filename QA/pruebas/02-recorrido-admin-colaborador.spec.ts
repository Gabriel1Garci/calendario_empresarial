// Prueba de punta a punta: el recorrido manual de la Rebanada 0 (admin crea un colaborador, bloqueo,
// desbloqueo y desactivación). Es una sola historia en serie: cada paso depende del anterior y de
// una única base de datos de QA vacía.

import { expect, test, type BrowserContext, type Page } from '@playwright/test';
import { accionesAuditadas } from '../ayudas/auditoria';
import { adminContrasenaInicial, adminContrasenaNueva, adminCorreo, colaborador } from '../ayudas/entorno';
import { PantallaCambiarContrasena, PantallaInicio, PantallaLogin, PantallaUsuarios } from '../ayudas/pantallas';

test.describe.configure({ mode: 'serial' });

test.describe('Recorrido del administrador y el colaborador', () => {
  let contextoAdmin: BrowserContext;
  let contextoColaborador: BrowserContext;
  let paginaAdmin: Page;
  let paginaColaborador: Page;

  test.beforeAll(async ({ browser }) => {
    // Dos contextos = dos ventanas privadas con cookies separadas.
    // Los contextos creados a mano no heredan la configuración: se pasa el baseURL del proyecto.
    const baseURL = test.info().project.use.baseURL;
    contextoAdmin = await browser.newContext({ baseURL });
    contextoColaborador = await browser.newContext({ baseURL });
    paginaAdmin = await contextoAdmin.newPage();
    paginaColaborador = await contextoColaborador.newPage();
  });

  // Como los contextos son manuales, Playwright no toma capturas solo: se adjuntan si una prueba falla.
  test.afterEach(async ({}, testInfo) => {
    if (testInfo.status === testInfo.expectedStatus) return;
    await testInfo.attach('captura-admin', { body: await paginaAdmin.screenshot(), contentType: 'image/png' });
    await testInfo.attach('captura-colaborador', { body: await paginaColaborador.screenshot(), contentType: 'image/png' });
  });

  test.afterAll(async () => {
    await contextoAdmin.close();
    await contextoColaborador.close();
  });

  test('el admin inicial entra y está obligado a cambiar su contraseña', async () => {
    const login = new PantallaLogin(paginaAdmin);
    await login.abrir();
    await login.iniciarSesion(adminCorreo(), adminContrasenaInicial());

    const cambio = new PantallaCambiarContrasena(paginaAdmin);
    await cambio.esperarVisible();
    await cambio.cambiar(adminContrasenaInicial(), adminContrasenaNueva);

    await new PantallaInicio(paginaAdmin).esperarSaludo('Administrador', 'Administrador');
  });

  test('la cookie de sesión es httpOnly', async () => {
    const cookies = await contextoAdmin.cookies();
    const sesion = cookies.find((cookie) => cookie.name === 'gl_sesion');
    expect(sesion, 'debe existir la cookie gl_sesion').toBeDefined();
    expect(sesion!.httpOnly).toBe(true);
    expect(sesion!.sameSite).not.toBe('None');
  });

  test('el admin crea un colaborador desde Usuarios', async () => {
    const inicio = new PantallaInicio(paginaAdmin);
    await inicio.irA('Usuarios');

    const usuarios = new PantallaUsuarios(paginaAdmin);
    await usuarios.esperarVisible();
    await usuarios.crearUsuario({
      nombre: colaborador.nombre,
      apellido: colaborador.apellido,
      cedula: colaborador.cedula,
      correo: colaborador.correo,
      rol: 'Colaborador',
      contrasena: colaborador.contrasenaInicial,
    });
    await usuarios.esperarEstado(colaborador.correo, 'Activo');
  });

  test('el colaborador entra en otra ventana, cambia su contraseña y no ve el menú Usuarios', async () => {
    const login = new PantallaLogin(paginaColaborador);
    await login.abrir();
    await login.iniciarSesion(colaborador.correo, colaborador.contrasenaInicial);

    const cambio = new PantallaCambiarContrasena(paginaColaborador);
    await cambio.esperarVisible();
    await cambio.cambiar(colaborador.contrasenaInicial, colaborador.contrasenaNueva);

    const inicio = new PantallaInicio(paginaColaborador);
    await inicio.esperarSaludo(colaborador.nombre, 'Colaborador');
    await expect(inicio.menu('Inicio')).toBeVisible();
    await expect(inicio.menu('Usuarios')).toHaveCount(0);
  });

  test('el colaborador cierra sesión y falla 5 veces: queda bloqueado', async () => {
    await paginaColaborador.getByRole('button', { name: 'Cerrar sesión' }).click();
    const login = new PantallaLogin(paginaColaborador);
    await expect(paginaColaborador.getByRole('button', { name: 'Iniciar sesión' })).toBeVisible();

    for (let intento = 1; intento <= 4; intento++) {
      await login.iniciarSesion(colaborador.correo, 'contrasena-equivocada');
      await login.esperarMensaje('Correo o contraseña incorrectos.');
    }
    await login.iniciarSesion(colaborador.correo, 'contrasena-equivocada');
    await login.esperarMensaje(/Tu usuario está bloqueado/);
  });

  test('el admin ve al colaborador "Bloqueado" y lo desbloquea', async () => {
    await paginaAdmin.reload();
    const usuarios = new PantallaUsuarios(paginaAdmin);
    await usuarios.esperarVisible();
    await usuarios.esperarEstado(colaborador.correo, 'Bloqueado');

    await usuarios.desbloquear(colaborador.correo);
    await usuarios.esperarEstado(colaborador.correo, 'Activo');
  });

  test('el colaborador vuelve a entrar tras el desbloqueo', async () => {
    const login = new PantallaLogin(paginaColaborador);
    await login.iniciarSesion(colaborador.correo, colaborador.contrasenaNueva);
    await new PantallaInicio(paginaColaborador).esperarSaludo(colaborador.nombre, 'Colaborador');
  });

  test('el admin desactiva al colaborador y su sesión se cierra', async () => {
    const usuarios = new PantallaUsuarios(paginaAdmin);
    await usuarios.desactivar(colaborador.correo);
    await usuarios.esperarEstado(colaborador.correo, 'Inactivo');

    // La siguiente navegación del colaborador (recargar) debe terminar en el login.
    await paginaColaborador.reload();
    await expect(paginaColaborador.getByRole('button', { name: 'Iniciar sesión' })).toBeVisible();
    await expect(paginaColaborador.getByText(/Hola, /)).toHaveCount(0);
  });

  test('la auditoría registró todas las acciones del recorrido', async () => {
    const acciones = accionesAuditadas();
    for (const esperada of [
      'login_exitoso',
      'contrasena_cambiada',
      'usuario_creado',
      'login_fallido',
      'usuario_bloqueado',
      'usuario_desbloqueado',
      'usuario_desactivado',
    ]) {
      expect(acciones, `falta la acción ${esperada} en la auditoría`).toContain(esperada);
    }
  });
});
