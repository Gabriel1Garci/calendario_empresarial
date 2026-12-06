// Prueba de punta a punta: el recorrido de la Rebanada 1 (organización). El admin crea a RRHH y a un supervisor;
// RRHH crea el departamento Ventas con su horario, límites y supervisor, revisa los feriados y crea un tipo de permiso.
// Es una sola historia en serie sobre la misma base de QA que usan las otras pruebas (por eso el admin entra con
// `entrarComoAdmin`, que sirve haya o no corrido antes la prueba 02).

import { expect, test, type BrowserContext, type Page } from '@playwright/test';
import { accionesAuditadas } from '../ayudas/auditoria';
import { rrhhOrganizacion, supervisorVentas } from '../ayudas/entorno';
import {
  PantallaCambiarContrasena,
  PantallaCatalogos,
  PantallaDepartamentos,
  PantallaFeriados,
  PantallaInicio,
  PantallaLogin,
  PantallaUsuarios,
} from '../ayudas/pantallas';
import { entrarComoAdmin } from '../ayudas/sesion';

test.describe.configure({ mode: 'serial' });

test.describe('Organización: departamentos, feriados y catálogos con RRHH', () => {
  let contextoAdmin: BrowserContext;
  let contextoRrhh: BrowserContext;
  let paginaAdmin: Page;
  let paginaRrhh: Page;

  const nombreSupervisor = `${supervisorVentas.nombre} ${supervisorVentas.apellido}`;

  test.beforeAll(async ({ browser }) => {
    const baseURL = test.info().project.use.baseURL;
    contextoAdmin = await browser.newContext({ baseURL });
    contextoRrhh = await browser.newContext({ baseURL });
    paginaAdmin = await contextoAdmin.newPage();
    paginaRrhh = await contextoRrhh.newPage();
  });

  test.afterEach(async ({}, testInfo) => {
    if (testInfo.status === testInfo.expectedStatus) return;
    await testInfo.attach('captura-admin', { body: await paginaAdmin.screenshot(), contentType: 'image/png' });
    await testInfo.attach('captura-rrhh', { body: await paginaRrhh.screenshot(), contentType: 'image/png' });
  });

  test.afterAll(async () => {
    await contextoAdmin.close();
    await contextoRrhh.close();
  });

  test('el admin crea una persona de RRHH y un supervisor', async () => {
    await entrarComoAdmin(paginaAdmin);
    await new PantallaInicio(paginaAdmin).irA('Usuarios');

    const usuarios = new PantallaUsuarios(paginaAdmin);
    await usuarios.esperarVisible();
    for (const [persona, rol] of [
      [rrhhOrganizacion, 'Recursos Humanos'],
      [supervisorVentas, 'Supervisor'],
    ] as const) {
      await usuarios.crearUsuario({
        nombre: persona.nombre,
        apellido: persona.apellido,
        cedula: persona.cedula,
        correo: persona.correo,
        rol,
        contrasena: persona.contrasenaInicial,
      });
      await usuarios.esperarEstado(persona.correo, 'Activo');
    }
  });

  test('RRHH entra, cambia su contraseña y ve las cinco opciones de su menú', async () => {
    const login = new PantallaLogin(paginaRrhh);
    await login.abrir();
    await login.iniciarSesion(rrhhOrganizacion.correo, rrhhOrganizacion.contrasenaInicial);

    const cambio = new PantallaCambiarContrasena(paginaRrhh);
    await cambio.esperarVisible();
    await cambio.cambiar(rrhhOrganizacion.contrasenaInicial, rrhhOrganizacion.contrasenaNueva);

    const inicio = new PantallaInicio(paginaRrhh);
    await inicio.esperarSaludo(rrhhOrganizacion.nombre, 'Recursos Humanos');
    // Con la ventana de 1280 px las cinco opciones deben caber en la barra superior.
    for (const opcion of ['Inicio', 'Usuarios', 'Organización', 'Mis solicitudes', 'Aprobaciones']) {
      await expect(inicio.menu(opcion)).toBeVisible();
    }
    // Departamentos, Feriados y Catálogos se llegan por el desplegable "Organización".
    await inicio.menu('Organización').click();
    for (const entrada of PantallaInicio.entradasDeOrganizacion) {
      await expect(paginaRrhh.getByRole('menuitem', { name: entrada, exact: true })).toBeVisible();
    }
    await paginaRrhh.keyboard.press('Escape');
  });

  test('RRHH crea el departamento Ventas', async () => {
    await new PantallaInicio(paginaRrhh).irA('Departamentos');
    const departamentos = new PantallaDepartamentos(paginaRrhh);
    await departamentos.esperarVisible();
    await departamentos.crear('Ventas');
    await departamentos.esperarEnFila('Ventas', 'Sin supervisor');
  });

  test('un horario nocturno de 8 horas efectivas se rechaza con el máximo legal', async () => {
    const departamentos = new PantallaDepartamentos(paginaRrhh);
    await departamentos.prepararHorario('Ventas', { entrada: '21:00', salida: '06:00', almuerzo: 60 });
    await departamentos.guardarDialogo();
    await departamentos.esperarMensajeEnDialogo(
      'El horario tiene 8 h efectivas y excede el máximo legal de 7 h para jornada nocturna.',
    );
    await departamentos.cancelarDialogo();
  });

  test('RRHH guarda el horario 22:00–06:00 y la tabla lo muestra como nocturna', async () => {
    const departamentos = new PantallaDepartamentos(paginaRrhh);
    await departamentos.cambiarHorario('Ventas', { entrada: '22:00', salida: '06:00', almuerzo: 60 });
    await departamentos.esperarEnFila('Ventas', /nocturna/);
  });

  test('RRHH sube los límites del departamento a 2 por día y 3 por hora', async () => {
    const departamentos = new PantallaDepartamentos(paginaRrhh);
    await departamentos.cambiarLimites('Ventas', '2', '3');
    await departamentos.esperarEnFila('Ventas', /2\s*3/);
  });

  test('el admin ubica al supervisor en Ventas', async () => {
    // La lista de departamentos de la ventana del admin se cargó antes de que existiera Ventas: se recarga la ventana.
    await paginaAdmin.reload();
    const usuarios = new PantallaUsuarios(paginaAdmin);
    await usuarios.esperarVisible();
    await usuarios.ubicarEnDepartamento(supervisorVentas.correo, 'Ventas');
    await usuarios.esperarEstado(supervisorVentas.correo, 'Ventas');
  });

  test('RRHH asigna al supervisor en Ventas', async () => {
    await paginaRrhh.reload();
    await new PantallaInicio(paginaRrhh).irA('Departamentos');
    const departamentos = new PantallaDepartamentos(paginaRrhh);
    await departamentos.esperarVisible();
    await departamentos.asignarSupervisor('Ventas', nombreSupervisor);
    await departamentos.esperarEnFila('Ventas', nombreSupervisor);
  });

  test('RRHH ve los feriados precargados del año, agrega Carnaval y lo desactiva', async () => {
    await new PantallaInicio(paginaRrhh).irA('Feriados');
    const feriados = new PantallaFeriados(paginaRrhh);
    await feriados.esperarVisible();
    // Los precargados se repiten cada año: su fila lleva la casilla "Cada año", así que se busca por nombre accesible.
    await feriados.esperarFilaAccesible('Navidad', 'Precargado');
    await feriados.esperarCadaAnio('Navidad');

    await feriados.agregar('Carnaval', { desde: new Date(new Date().getFullYear(), 1, 16, 12) });
    await feriados.esperarEnFila('Carnaval', 'Agregado por RRHH');
    await feriados.esperarEnFila('Carnaval', 'Activo');

    await feriados.desactivar('Carnaval');
    await feriados.esperarEnFila('Carnaval', 'Inactivo');
  });

  test('RRHH crea el tipo de permiso Mudanza sin goce', async () => {
    // Si "Catálogos" no se pudiera pulsar a 1280 px, esta prueba fallaría aquí.
    await new PantallaInicio(paginaRrhh).irA('Catálogos');
    const catalogos = new PantallaCatalogos(paginaRrhh);
    await catalogos.esperarVisible();
    await catalogos.agregarTipoPermisoSinGoce('Mudanza');
    await catalogos.esperarEnFila('Mudanza', 'Sin goce');
  });

  test('la auditoría registró la organización', async () => {
    const acciones = accionesAuditadas();
    for (const esperada of [
      'departamento_creado',
      'departamento_editado',
      'horario_cambiado',
      'limites_cambiados',
      'feriado_creado',
      'feriado_editado',
      'tipo_permiso_creado',
    ]) {
      expect(acciones, `falta la acción ${esperada} en la auditoría`).toContain(esperada);
    }
  });
});
