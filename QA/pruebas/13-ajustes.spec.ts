// Prueba de punta a punta: los ajustes de Admin, feriados y permisos. (a) El Admin pone contraseña temporal a un supervisor que creó
// RRHH (con la ventana a 1366×768 comprueba que el botón cabe) y este debe cambiarla al entrar; (b) RRHH crea un feriado de varios
// días, uno que se repite cada año (aparece en el año siguiente con "Cada año", no en el anterior) y ve rechazado un rango que choca;
// (c) una colaboradora pide un permiso por horas de varios días, el texto muestra el rango y las horas, y se aprueba en dos niveles.
// El escenario se arma por la API; es una sola historia en serie sobre la base compartida de QA.

import { expect, test, type Browser, type BrowserContext, type Page } from '@playwright/test';
import { crearDepartamento, crearUsuario, idDelTipoDePermiso, SesionApi } from '../ayudas/api';
import { departamentoAjustes, personasAjustes as personas } from '../ayudas/entorno';
import { diaLaborableDespuesDe, formatoDDMMAAAA, proximoDiaLaborable } from '../ayudas/fechas';
import {
  PantallaAprobaciones,
  PantallaCambiarContrasena,
  PantallaFeriados,
  PantallaInicio,
  PantallaLogin,
  PantallaMisSolicitudes,
  PantallaUsuarios,
} from '../ayudas/pantallas';
import { entrarComoAdmin } from '../ayudas/sesion';

test.describe.configure({ mode: 'serial' });

type Nombre = 'admin' | 'rrhh' | 'supervisor' | 'colaboradora';

test.describe('Ajustes: contraseña del Admin, feriados por rango y recurrentes, permiso por horas de varios días', () => {
  const anio = new Date().getFullYear();
  const nombreSupervisor = `${personas.supervisor.nombre} ${personas.supervisor.apellido}`;
  const nombreColaboradora = `${personas.colaboradora.nombre} ${personas.colaboradora.apellido}`;

  // Feriado de tres días (23 al 25 de febrero del año actual) y uno recurrente (11 de marzo): ninguno es feriado fijo ni choca con la prueba 04.
  const rangoDeFeria = { desde: new Date(anio, 1, 23, 12), hasta: new Date(anio, 1, 25, 12) };
  const diaRecurrente = new Date(anio, 2, 11, 12);
  const nombreDeFeria = 'Feria Regional';
  const nombreRecurrente = 'Aniversario de la Empresa';

  // Permiso por horas de tres días laborables seguidos, lejos en el futuro.
  const inicioPermiso = proximoDiaLaborable(45);
  const finPermiso = diaLaborableDespuesDe(diaLaborableDespuesDe(inicioPermiso));
  const franja = { desde: '09:00', hasta: '11:00' };
  const textoDelPermiso = `${formatoDDMMAAAA(inicioPermiso)} al ${formatoDDMMAAAA(finPermiso)}, ${franja.desde}–${franja.hasta}`;

  const sesiones = new Map<string, SesionApi>();
  const contextos = new Map<string, BrowserContext>();
  const paginas = new Map<string, Page>();
  const pagina = (nombre: Nombre) => paginas.get(nombre)!;

  /** Abre una ventana nueva; con `sesion` entra ya autenticada como esa persona. */
  async function abrirNavegador(browser: Browser, nombre: Nombre, sesion?: SesionApi, viewport?: { width: number; height: number }) {
    const baseURL = test.info().project.use.baseURL;
    const contexto = await browser.newContext({ baseURL, viewport, storageState: sesion ? await sesion.estadoDeNavegador() : undefined });
    contextos.set(nombre, contexto);
    const nueva = await contexto.newPage();
    paginas.set(nombre, nueva);
    if (sesion) {
      await nueva.goto('/');
      await new PantallaInicio(nueva).esperarTexto(`Hola, ${personas[nombre as 'rrhh' | 'colaboradora'].nombre}`);
    }
    return nueva;
  }

  test.afterEach(async ({}, testInfo) => {
    if (testInfo.status === testInfo.expectedStatus) return;
    for (const [nombre, paginaDelContexto] of paginas) {
      await testInfo.attach(`captura-${nombre}`, { body: await paginaDelContexto.screenshot(), contentType: 'image/png' });
    }
  });

  test.afterAll(async () => {
    for (const contexto of contextos.values()) await contexto.close();
    for (const sesion of sesiones.values()) await sesion.cerrar();
  });

  test('el escenario: el admin crea a RRHH y a la colaboradora; RRHH crea el departamento y al supervisor', async ({ browser }) => {
    const baseURL = test.info().project.use.baseURL!;
    const admin = await SesionApi.admin(baseURL);
    await crearUsuario(admin, personas.rrhh, 'rrhh', null);
    const rrhh = await SesionApi.persona(baseURL, personas.rrhh);
    sesiones.set('rrhh', rrhh);

    const departamentoId = await crearDepartamento(rrhh, departamentoAjustes, { porDia: 2, porHora: 2 });
    // RRHH crea al supervisor (su contraseña se resetea después por pantalla); el Admin lo ubica en el departamento.
    const supervisorId = await crearUsuario(rrhh, personas.supervisor, 'supervisor', null);
    await admin.llamar('put', `/api/usuarios/${supervisorId}`, 200, { departamento_id: departamentoId });
    await crearUsuario(admin, personas.colaboradora, 'colaborador', departamentoId);
    await rrhh.llamar('put', `/api/departamentos/${departamentoId}`, 200, { nombre: departamentoAjustes, supervisor_id: supervisorId });
    await admin.cerrar();

    sesiones.set('colaboradora', await SesionApi.persona(baseURL, personas.colaboradora));
    await abrirNavegador(browser, 'rrhh', rrhh);
    await abrirNavegador(browser, 'colaboradora', sesiones.get('colaboradora'));
    // El Admin usa una ventana de 1366×768 (portátil común) para comprobar que la tabla de usuarios cabe; el supervisor entra por pantalla.
    await abrirNavegador(browser, 'admin', undefined, { width: 1366, height: 768 });
    await abrirNavegador(browser, 'supervisor');
  });

  test('el Admin ve "Contraseña temporal" en la fila del supervisor a 1366×768, sin desbordar, y se la asigna', async () => {
    await entrarComoAdmin(pagina('admin'));
    await new PantallaInicio(pagina('admin')).irA('Usuarios');
    const usuarios = new PantallaUsuarios(pagina('admin'));
    await usuarios.esperarVisible();
    await usuarios.desplazarHastaFila(personas.supervisor.correo);
    await usuarios.esperarEstado(personas.supervisor.correo, 'Supervisor');
    await usuarios.esperarContrasenaTemporalSinDesbordar(personas.supervisor.correo);
    await usuarios.asignarContrasenaTemporal(personas.supervisor.correo, personas.supervisor.contrasenaTemporal);
    // La colaboradora (Uribe) viene después de Tapia en la lista paginada por apellido.
    await usuarios.desplazarHastaFila(personas.colaboradora.correo);
    await usuarios.esperarContrasenaTemporalSinDesbordar(personas.colaboradora.correo);
  });

  test('el supervisor entra con la temporal y debe cambiarla', async () => {
    const login = new PantallaLogin(pagina('supervisor'));
    await login.abrir();
    await login.iniciarSesion(personas.supervisor.correo, personas.supervisor.contrasenaTemporal);
    const cambio = new PantallaCambiarContrasena(pagina('supervisor'));
    await cambio.esperarVisible();
    await cambio.cambiar(personas.supervisor.contrasenaTemporal, personas.supervisor.contrasenaNueva);
    await new PantallaInicio(pagina('supervisor')).esperarSaludo(personas.supervisor.nombre, 'Supervisor');
  });

  test('RRHH crea un feriado de tres días: una fila por día', async () => {
    await new PantallaInicio(pagina('rrhh')).irA('Feriados');
    const feriados = new PantallaFeriados(pagina('rrhh'));
    await feriados.esperarVisible();
    await feriados.agregar(nombreDeFeria, rangoDeFeria);
    await expect(feriados.fila(nombreDeFeria)).toHaveCount(3);
    for (const dia of [23, 24, 25]) {
      await feriados.esperarEnFila(`${dia}/02/${anio}`, 'Agregado por RRHH');
    }
  });

  test('un rango que choca con un día ya feriado se rechaza entero con la fecha que choca', async () => {
    const feriados = new PantallaFeriados(pagina('rrhh'));
    await feriados.llenarFormulario('Feriado que choca', { desde: new Date(anio, 1, 25, 12), hasta: new Date(anio, 1, 26, 12) });
    await feriados.guardar();
    await feriados.esperarMensajeEnDialogo(`Ya hay un feriado el 25/02/${anio}.`);
    await feriados.cancelarDialogo();
    await expect(feriados.fila('Feriado que choca')).toHaveCount(0);
  });

  test('un feriado "Se repite cada año" aparece en el año siguiente con "Cada año" y no en el anterior', async () => {
    const feriados = new PantallaFeriados(pagina('rrhh'));
    await feriados.agregar(nombreRecurrente, { desde: diaRecurrente, recurrente: true });
    await feriados.esperarFilaAccesible(nombreRecurrente, `11/03/${anio}`, 'Agregado por RRHH');
    await feriados.esperarCadaAnio(nombreRecurrente);

    await feriados.cambiarAnio(anio, anio + 1);
    await feriados.esperarFilaAccesible(nombreRecurrente, `11/03/${anio + 1}`);
    await feriados.esperarCadaAnio(nombreRecurrente);
    // Los precargados también se repiten: ya no hay copias por año, pero se proyectan.
    await feriados.esperarFilaAccesible('Navidad', `25/12/${anio + 1}`);
    await feriados.esperarCadaAnio('Navidad');
    // El de tres días no se repite.
    await expect(feriados.filaAccesible(nombreDeFeria)).toHaveCount(0);

    await feriados.cambiarAnio(anio + 1, anio - 1);
    // Prueba positiva de que la tabla del año anterior ya cargó: Navidad (precargado desde este año) deja de aparecer.
    await expect(feriados.filaAccesible('Navidad')).toHaveCount(0);
    await expect(feriados.filaAccesible(nombreRecurrente)).toHaveCount(0);
  });

  test('la colaboradora pide un permiso por horas de tres días y ve el rango y las horas', async () => {
    const solicitudes = new PantallaMisSolicitudes(pagina('colaboradora'));
    await solicitudes.abrirDesdeMenu();
    await solicitudes.pedirPermisoPorHoras('Incapacidad CSS', inicioPermiso, finPermiso, franja.desde, franja.hasta);
    await solicitudes.esperarEstado('Permiso por horas', textoDelPermiso, 'Pendiente del supervisor');
  });

  test('el supervisor lo aprueba y RRHH da la aprobación final', async () => {
    const bandejaSupervisor = new PantallaAprobaciones(pagina('supervisor'));
    await bandejaSupervisor.abrirDesdeMenu();
    await bandejaSupervisor.esperarEnBandeja(nombreColaboradora, 'Permiso por horas');
    await expect(bandejaSupervisor.fila(nombreColaboradora, 'Permiso por horas')).toContainText(textoDelPermiso);
    await bandejaSupervisor.aprobar(nombreColaboradora, 'Permiso por horas');
    await bandejaSupervisor.esperarFueraDeLaBandeja(nombreColaboradora, 'Permiso por horas');

    const bandejaRrhh = new PantallaAprobaciones(pagina('rrhh'));
    await bandejaRrhh.abrirDesdeMenu();
    await bandejaRrhh.esperarEnBandeja(nombreColaboradora, 'Permiso por horas');
    await expect(bandejaRrhh.fila(nombreColaboradora, 'Permiso por horas')).toContainText(textoDelPermiso);
    await bandejaRrhh.aprobar(nombreColaboradora, 'Permiso por horas');
    await bandejaRrhh.esperarFueraDeLaBandeja(nombreColaboradora, 'Permiso por horas');
  });

  test('la colaboradora ve su permiso aprobado', async () => {
    // La lista se cargó antes de la aprobación: se recarga la ventana.
    await pagina('colaboradora').reload();
    const solicitudes = new PantallaMisSolicitudes(pagina('colaboradora'));
    await solicitudes.abrirDesdeMenu();
    await solicitudes.esperarEstado('Permiso por horas', textoDelPermiso, 'Aprobada');
  });
});
