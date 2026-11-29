// Prueba de punta a punta: RRHH gestiona usuarios. El admin crea a Nora y a Noel (RRHH); Nora no ve al admin, crea a
// Dora (colaboradora), la edita, la desactiva y reactiva, la desbloquea y le recupera la contraseña. A Noel lo edita,
// pero no le pone contraseña; a sí misma no se gestiona. Es una sola historia en serie sobre la base compartida de QA.

import { expect, test, type BrowserContext, type Page } from '@playwright/test';
import { accionesAuditadas } from '../ayudas/auditoria';
import { adminCorreo, colaboradoraDora, rrhhNoel, rrhhNora } from '../ayudas/entorno';
import { PantallaCambiarContrasena, PantallaInicio, PantallaLogin, PantallaUsuarios } from '../ayudas/pantallas';
import { entrarComoAdmin } from '../ayudas/sesion';

test.describe.configure({ mode: 'serial' });

test.describe('RRHH gestiona usuarios sin ver al Admin', () => {
  const nombresDeContextos = ['admin', 'rrhh', 'dora'] as const;
  const contextos = new Map<string, BrowserContext>();
  const paginas = new Map<string, Page>();
  const pagina = (nombre: (typeof nombresDeContextos)[number]) => paginas.get(nombre)!;

  test.beforeAll(async ({ browser }) => {
    const baseURL = test.info().project.use.baseURL;
    for (const nombre of nombresDeContextos) {
      const contexto = await browser.newContext({ baseURL });
      contextos.set(nombre, contexto);
      paginas.set(nombre, await contexto.newPage());
    }
  });

  test.afterEach(async ({}, testInfo) => {
    if (testInfo.status === testInfo.expectedStatus) return;
    for (const [nombre, paginaDelContexto] of paginas) {
      await testInfo.attach(`captura-${nombre}`, { body: await paginaDelContexto.screenshot(), contentType: 'image/png' });
    }
  });

  test.afterAll(async () => {
    for (const contexto of contextos.values()) await contexto.close();
  });

  test('el admin crea a dos personas de RRHH', async () => {
    await entrarComoAdmin(pagina('admin'));
    await new PantallaInicio(pagina('admin')).irA('Usuarios');
    const usuarios = new PantallaUsuarios(pagina('admin'));
    await usuarios.esperarVisible();
    for (const persona of [rrhhNora, rrhhNoel]) {
      await usuarios.crearUsuario({ ...persona, rol: 'Recursos Humanos', contrasena: persona.contrasenaInicial });
      await usuarios.esperarEstado(persona.correo, 'Activo');
    }
  });

  test('Nora (RRHH) entra, no ve al admin y solo puede dar tres roles', async () => {
    const login = new PantallaLogin(pagina('rrhh'));
    await login.abrir();
    await login.iniciarSesion(rrhhNora.correo, rrhhNora.contrasenaInicial);
    const cambio = new PantallaCambiarContrasena(pagina('rrhh'));
    await cambio.esperarVisible();
    await cambio.cambiar(rrhhNora.contrasenaInicial, rrhhNora.contrasenaNueva);
    const inicio = new PantallaInicio(pagina('rrhh'));
    await inicio.esperarSaludo(rrhhNora.nombre, 'Recursos Humanos');

    await inicio.irA('Usuarios');
    const usuarios = new PantallaUsuarios(pagina('rrhh'));
    await usuarios.esperarVisible();
    await expect(usuarios.fila(rrhhNoel.correo)).toBeVisible();
    await expect(usuarios.fila(adminCorreo())).toHaveCount(0);
    await usuarios.esperarRolesDelFormulario(['Colaborador', 'Supervisor', 'Gerencia'], ['Recursos Humanos', 'Administrador']);
  });

  test('Nora crea a Dora (colaboradora), que entra y cambia su contraseña', async () => {
    const usuarios = new PantallaUsuarios(pagina('rrhh'));
    await usuarios.crearUsuario({ ...colaboradoraDora, rol: 'Colaborador', contrasena: colaboradoraDora.contrasenaInicial });
    await usuarios.esperarEstado(colaboradoraDora.correo, 'Activo');

    const login = new PantallaLogin(pagina('dora'));
    await login.abrir();
    await login.iniciarSesion(colaboradoraDora.correo, colaboradoraDora.contrasenaInicial);
    const cambio = new PantallaCambiarContrasena(pagina('dora'));
    await cambio.esperarVisible();
    await cambio.cambiar(colaboradoraDora.contrasenaInicial, colaboradoraDora.contrasenaNueva);
    await new PantallaInicio(pagina('dora')).esperarSaludo(colaboradoraDora.nombre, 'Colaborador');
  });

  test('Nora gestiona a Dora, pero no a sí misma', async () => {
    await new PantallaUsuarios(pagina('rrhh')).esperarVistaDeRrhh(colaboradoraDora.correo, rrhhNora.correo, adminCorreo());
  });

  test('Nora edita el apellido de Dora', async () => {
    const usuarios = new PantallaUsuarios(pagina('rrhh'));
    await usuarios.editarApellido(colaboradoraDora.correo, 'Dominguez');
    await expect(usuarios.fila(colaboradoraDora.correo)).toContainText('Dominguez');
  });

  test('Nora desactiva a Dora, su sesión se cierra, y la reactiva', async () => {
    const usuarios = new PantallaUsuarios(pagina('rrhh'));
    await usuarios.desactivar(colaboradoraDora.correo);
    await usuarios.esperarEstado(colaboradoraDora.correo, 'Inactivo');
    await pagina('dora').reload();
    await expect(pagina('dora').getByRole('button', { name: 'Iniciar sesión' })).toBeVisible();

    await usuarios.activar(colaboradoraDora.correo);
    await usuarios.esperarEstado(colaboradoraDora.correo, 'Activo');
  });

  test('Dora falla 5 veces, queda bloqueada y Nora la desbloquea', async () => {
    const login = new PantallaLogin(pagina('dora'));
    for (let intento = 1; intento <= 4; intento++) {
      await login.iniciarSesion(colaboradoraDora.correo, 'contrasena-equivocada');
      await login.esperarMensaje('Correo o contraseña incorrectos.');
    }
    await login.iniciarSesion(colaboradoraDora.correo, 'contrasena-equivocada');
    await login.esperarMensaje(/Pide a Recursos Humanos o al administrador/);

    await pagina('rrhh').reload();
    const usuarios = new PantallaUsuarios(pagina('rrhh'));
    await usuarios.esperarVisible();
    await usuarios.esperarEstado(colaboradoraDora.correo, 'Bloqueado');
    await usuarios.desbloquear(colaboradoraDora.correo);
    await usuarios.esperarEstado(colaboradoraDora.correo, 'Activo');
  });

  test('Nora le recupera la contraseña a Dora, que debe cambiarla al entrar', async () => {
    await new PantallaUsuarios(pagina('rrhh')).asignarContrasenaTemporal(colaboradoraDora.correo, colaboradoraDora.contrasenaTemporal);
    const login = new PantallaLogin(pagina('dora'));
    await login.iniciarSesion(colaboradoraDora.correo, colaboradoraDora.contrasenaTemporal);
    await new PantallaCambiarContrasena(pagina('dora')).esperarVisible();
  });

  test('Nora edita a Noel (RRHH), pero no puede ponerle contraseña ni cambiarle el rol', async () => {
    const usuarios = new PantallaUsuarios(pagina('rrhh'));
    await expect(usuarios.fila(rrhhNoel.correo).getByRole('button', { name: 'Editar', exact: true })).toBeVisible();
    await expect(usuarios.fila(rrhhNoel.correo).getByRole('button', { name: 'Contraseña temporal' })).toHaveCount(0);
    await usuarios.esperarRolNoEditable(rrhhNoel.correo);
    await usuarios.editarApellido(rrhhNoel.correo, 'Nieto');
    await expect(usuarios.fila(rrhhNoel.correo)).toContainText('Nieto');
  });

  test('la auditoría registró toda la gestión', async () => {
    const acciones = accionesAuditadas();
    for (const esperada of [
      'usuario_creado',
      'usuario_editado',
      'usuario_desactivado',
      'usuario_activado',
      'usuario_bloqueado',
      'usuario_desbloqueado',
      'contrasena_temporal_asignada',
    ]) {
      expect(acciones, `falta la acción ${esperada} en la auditoría`).toContain(esperada);
    }
  });
});
