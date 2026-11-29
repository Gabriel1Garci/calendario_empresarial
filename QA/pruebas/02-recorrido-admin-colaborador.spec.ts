// Prueba de punta a punta: el recorrido manual de la Rebanada 0 (el admin crea un colaborador y una persona de RRHH;
// bloqueo y desbloqueo; contraseñas temporales; desactivación). Es una sola historia en serie: cada paso depende
// del anterior y de una única base de datos de QA vacía. La desactivación va al final porque cierra la sesión.

import { expect, test, type BrowserContext, type Page } from '@playwright/test';
import { accionesAuditadas } from '../ayudas/auditoria';
import { adminContrasenaInicial, adminContrasenaNueva, adminCorreo, colaborador, rrhh } from '../ayudas/entorno';
import { PantallaCambiarContrasena, PantallaInicio, PantallaLogin, PantallaUsuarios } from '../ayudas/pantallas';

test.describe.configure({ mode: 'serial' });

test.describe('Recorrido del administrador, el colaborador y RRHH', () => {
  let contextoAdmin: BrowserContext;
  let contextoColaborador: BrowserContext;
  let contextoRrhh: BrowserContext;
  let paginaAdmin: Page;
  let paginaColaborador: Page;
  let paginaRrhh: Page;

  test.beforeAll(async ({ browser }) => {
    // Tres contextos = tres ventanas privadas con cookies separadas.
    // Los contextos creados a mano no heredan la configuración: se pasa el baseURL del proyecto.
    const baseURL = test.info().project.use.baseURL;
    contextoAdmin = await browser.newContext({ baseURL });
    contextoColaborador = await browser.newContext({ baseURL });
    contextoRrhh = await browser.newContext({ baseURL });
    paginaAdmin = await contextoAdmin.newPage();
    paginaColaborador = await contextoColaborador.newPage();
    paginaRrhh = await contextoRrhh.newPage();
  });

  // Como los contextos son manuales, Playwright no toma capturas solo: se adjuntan si una prueba falla.
  test.afterEach(async ({}, testInfo) => {
    if (testInfo.status === testInfo.expectedStatus) return;
    await testInfo.attach('captura-admin', { body: await paginaAdmin.screenshot(), contentType: 'image/png' });
    await testInfo.attach('captura-colaborador', { body: await paginaColaborador.screenshot(), contentType: 'image/png' });
    await testInfo.attach('captura-rrhh', { body: await paginaRrhh.screenshot(), contentType: 'image/png' });
  });

  test.afterAll(async () => {
    await contextoAdmin.close();
    await contextoColaborador.close();
    await contextoRrhh.close();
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

  test('el admin falla el login 6 veces desde otra ventana y nunca queda bloqueado', async ({ browser }) => {
    const contextoExtra = await browser.newContext({ baseURL: test.info().project.use.baseURL });
    try {
      const pagina = await contextoExtra.newPage();
      const login = new PantallaLogin(pagina);
      await login.abrir();
      for (let intento = 1; intento <= 6; intento++) {
        await login.iniciarSesion(adminCorreo(), 'contrasena-equivocada');
        await login.esperarMensaje('Correo o contraseña incorrectos.');
      }
      await expect(pagina.getByText(/bloqueado/)).toHaveCount(0);
      // Con la contraseña correcta entra igual: el admin no se bloquea por fallos.
      await login.iniciarSesion(adminCorreo(), adminContrasenaNueva);
      await new PantallaInicio(pagina).esperarSaludo('Administrador', 'Administrador');
    } finally {
      await contextoExtra.close();
    }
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

  test('el admin crea una persona de RRHH', async () => {
    const usuarios = new PantallaUsuarios(paginaAdmin);
    await usuarios.crearUsuario({
      nombre: rrhh.nombre,
      apellido: rrhh.apellido,
      cedula: rrhh.cedula,
      correo: rrhh.correo,
      rol: 'Recursos Humanos',
      contrasena: rrhh.contrasenaInicial,
    });
    await usuarios.esperarEstado(rrhh.correo, 'Activo');
  });

  test('RRHH entra, cambia su contraseña y gestiona Usuarios sin ver al Admin', async () => {
    const login = new PantallaLogin(paginaRrhh);
    await login.abrir();
    await login.iniciarSesion(rrhh.correo, rrhh.contrasenaInicial);

    const cambio = new PantallaCambiarContrasena(paginaRrhh);
    await cambio.esperarVisible();
    await cambio.cambiar(rrhh.contrasenaInicial, rrhh.contrasenaNueva);

    const inicio = new PantallaInicio(paginaRrhh);
    await inicio.esperarSaludo(rrhh.nombre, 'Recursos Humanos');
    await inicio.irA('Usuarios');
    // Gestiona al colaborador, no a sí misma, y el admin no aparece en su lista.
    await new PantallaUsuarios(paginaRrhh).esperarVistaDeRrhh(colaborador.correo, rrhh.correo, adminCorreo());
  });

  test('RRHH asigna una contraseña temporal al colaborador y su sesión se cierra', async () => {
    await new PantallaUsuarios(paginaRrhh).asignarContrasenaTemporal(colaborador.correo, colaborador.contrasenaTemporal);

    // Recargar la ventana del colaborador: su sesión ya no existe y termina en el login.
    await paginaColaborador.reload();
    await expect(paginaColaborador.getByRole('button', { name: 'Iniciar sesión' })).toBeVisible();
  });

  test('el colaborador entra con la contraseña temporal y debe cambiarla', async () => {
    const login = new PantallaLogin(paginaColaborador);
    await login.iniciarSesion(colaborador.correo, colaborador.contrasenaTemporal);
    await new PantallaCambiarContrasena(paginaColaborador).esperarVisible();
  });

  test('el admin asigna una contraseña temporal a RRHH y esa persona debe cambiarla', async () => {
    // Un admin solo puede hacerlo sobre RRHH: esa es la única fila con el botón.
    await new PantallaUsuarios(paginaAdmin).asignarContrasenaTemporal(rrhh.correo, rrhh.contrasenaTemporal);

    await paginaRrhh.reload();
    const login = new PantallaLogin(paginaRrhh);
    await expect(paginaRrhh.getByRole('button', { name: 'Iniciar sesión' })).toBeVisible();
    await login.iniciarSesion(rrhh.correo, rrhh.contrasenaTemporal);
    await new PantallaCambiarContrasena(paginaRrhh).esperarVisible();
  });

  test('el admin desactiva al colaborador y su sesión se cierra', async () => {
    const usuarios = new PantallaUsuarios(paginaAdmin);
    await usuarios.desactivar(colaborador.correo);
    await usuarios.esperarEstado(colaborador.correo, 'Inactivo');

    // Recargar la ventana del colaborador: debe terminar en el login.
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
      'contrasena_temporal_asignada',
      'usuario_desactivado',
    ]) {
      expect(acciones, `falta la acción ${esperada} en la auditoría`).toContain(esperada);
    }
  });
});
