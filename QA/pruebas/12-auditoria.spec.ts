// Prueba de punta a punta: el recorrido de la Rebanada 7 (consulta de la auditoría). El escenario se arma por la API: el admin crea a
// Valeria (RRHH), a Hugo (Gerencia) y a Cora (colaboradora de Archivo Central); Cora pide unas vacaciones y las cancela, y eso deja
// eventos de solicitud con valor anterior y nuevo. Lo que se prueba: RRHH abre Reportes → Auditoría, filtra por Persona (Cora) y por
// Tipo = Solicitudes, abre "Ver" y ve "Antes" y "Después"; con Tipo = Sesión no aparece ningún evento del Admin (ni en la pantalla ni
// en la API, que además lo oculta de la lista de personas); el Admin entra a Auditoría y sí ve su inicio de sesión; Gerencia no ve
// "Auditoría" y la API le responde 403; la tabla no tiene botones de editar ni borrar. Es una sola historia en serie sobre la base
// compartida de QA.

import { expect, test, type Browser, type BrowserContext, type Page } from '@playwright/test';
import { crearDepartamento, crearUsuario, SesionApi } from '../ayudas/api';
import { capturar } from '../ayudas/capturas';
import { departamentoAuditoria, personasAuditoria as personas } from '../ayudas/entorno';
import { formatoAAAAMMDD, proximoDiaLaborable } from '../ayudas/fechas';
import { PantallaAuditoria, PantallaInicio } from '../ayudas/pantallas';
import { entrarComoAdmin } from '../ayudas/sesion';

test.describe.configure({ mode: 'serial' });

type Nombre = 'rrhh' | 'gerencia' | 'cora';

test.describe('Auditoría: consulta con filtros, detalle, solo lectura y quién la ve', () => {
  const nombreCora = `${personas.cora.nombre} ${personas.cora.apellido}`;

  const sesiones = new Map<Nombre, SesionApi>();
  const contextos = new Map<string, BrowserContext>();
  const paginas = new Map<string, Page>();
  const pagina = (nombre: string) => paginas.get(nombre)!;
  const erroresDeConsola = new Map<string, string[]>();

  /** Vigila la consola de una página para el último test. */
  function vigilar(nombre: string, nueva: Page) {
    const errores: string[] = [];
    erroresDeConsola.set(nombre, errores);
    nueva.on('console', (mensaje) => {
      if (mensaje.type() === 'error') errores.push(mensaje.text());
    });
    nueva.on('pageerror', (error) => errores.push(`pageerror: ${error.message}`));
  }

  /** Abre un navegador ya autenticado como esa persona. */
  async function abrirNavegador(browser: Browser, nombre: Nombre) {
    const baseURL = test.info().project.use.baseURL;
    const contexto = await browser.newContext({ baseURL, storageState: await sesiones.get(nombre)!.estadoDeNavegador() });
    contextos.set(nombre, contexto);
    const nueva = await contexto.newPage();
    paginas.set(nombre, nueva);
    vigilar(nombre, nueva);
    await nueva.goto('/');
    await new PantallaInicio(nueva).esperarTexto(`Hola, ${personas[nombre].nombre}`);
    return nueva;
  }

  /** Todos los eventos de una consulta (recorre las páginas de 100 en 100). */
  async function todosLosEventos(sesion: SesionApi, consulta: string): Promise<any[]> {
    const eventos: any[] = [];
    for (let numero = 1; ; numero++) {
      const respuesta = await sesion.llamar('get', `/api/auditoria?${consulta}&por_pagina=100&pagina=${numero}`, 200);
      eventos.push(...respuesta.eventos);
      if (numero >= respuesta.total_paginas) return eventos;
    }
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

  test('el admin crea a las tres personas y RRHH el departamento; Cora pide vacaciones y las cancela', async ({ browser }) => {
    const baseURL = test.info().project.use.baseURL!;
    const admin = await SesionApi.admin(baseURL);
    await crearUsuario(admin, personas.rrhh, 'rrhh', null);
    const rrhh = await SesionApi.persona(baseURL, personas.rrhh);
    sesiones.set('rrhh', rrhh);
    const departamentoId = await crearDepartamento(rrhh, departamentoAuditoria, { porDia: 3, porHora: 3 });
    await crearUsuario(admin, personas.gerencia, 'gerencia', null);
    await crearUsuario(admin, personas.cora, 'colaborador', departamentoId);
    await admin.cerrar();
    for (const nombre of ['gerencia', 'cora'] as const) sesiones.set(nombre, await SesionApi.persona(baseURL, personas[nombre]));

    // Vacaciones de un día laborable lejano, pedidas y canceladas: dos eventos "de" Cora, el segundo con estado anterior y nuevo.
    const dia = formatoAAAAMMDD(proximoDiaLaborable(75));
    const solicitud = await sesiones.get('cora')!.llamar('post', '/api/solicitudes', 201, { tipo: 'vacaciones', fecha_inicio: dia, fecha_fin: dia });
    await sesiones.get('cora')!.llamar('post', `/api/solicitudes/${solicitud.id}/cancelar`, 200, {});

    await abrirNavegador(browser, 'rrhh');
    await abrirNavegador(browser, 'gerencia');
  });

  test('RRHH abre Reportes → Auditoría, filtra por Persona y por Tipo = Solicitudes, y ve solo los eventos de Cora', async () => {
    const inicio = new PantallaInicio(pagina('rrhh'));
    await inicio.esperarEntradasDeReportes(['Panel de Gerencia', 'Auditoría'], []);
    const auditoria = new PantallaAuditoria(pagina('rrhh'));
    await auditoria.abrirDesdeMenu();
    await auditoria.esperarTexto('Todas las personas');
    await auditoria.esperarTexto('Todos los tipos');
    for (const columna of ['Fecha y hora', 'Acción', 'Quién', 'A nombre de', 'IP', 'Detalle']) await auditoria.esperarTexto(columna);

    await auditoria.filtrarPorPersona(nombreCora);
    await auditoria.filtrarPorTipo('Solicitudes');
    await auditoria.esperarFila('Solicitud enviada', nombreCora);
    await auditoria.esperarFila('Solicitud cancelada', nombreCora);
    // Con Tipo = Solicitudes no quedan eventos de sesión ni de usuarios de esa persona.
    await auditoria.esperarSinFila('Inicio de sesión');
    await auditoria.esperarSinFila('Usuario creado');
    await auditoria.esperarTexto(/Página 1 de 1/);
    await capturar(pagina('rrhh'), 'auditoria-filtrada');
  });

  test('RRHH abre "Ver" de la cancelación y ve el detalle con "Antes" y "Después"', async () => {
    const auditoria = new PantallaAuditoria(pagina('rrhh'));
    await auditoria.verDetalle('Solicitud cancelada', nombreCora);
    await capturar(pagina('rrhh'), 'auditoria-detalle');
    await auditoria.cerrarDetalle();
  });

  test('la tabla es de solo lectura: sin botones de editar ni borrar', async () => {
    await new PantallaAuditoria(pagina('rrhh')).esperarSoloLectura();
  });

  test('"Limpiar filtros" devuelve Persona y Tipo a "Todas" y "Todos los tipos"', async () => {
    const auditoria = new PantallaAuditoria(pagina('rrhh'));
    await auditoria.limpiarFiltros();
    await auditoria.esperarTexto('Todas las personas');
    await auditoria.esperarTexto('Todos los tipos');
  });

  test('con Tipo = Sesión RRHH no ve ningún evento del Admin, ni en la pantalla ni en la API', async () => {
    const auditoria = new PantallaAuditoria(pagina('rrhh'));
    await auditoria.filtrarPorTipo('Sesión');
    await auditoria.esperarFila('Inicio de sesión');
    await auditoria.esperarSinFila('Administrador');

    // La API: ningún evento de sesión del Admin en todas las páginas, y el Admin no está en la lista de personas del filtro.
    const rrhh = sesiones.get('rrhh')!;
    const eventosDeRrhh = await todosLosEventos(rrhh, 'tipo=sesion');
    expect(eventosDeRrhh.length).toBeGreaterThan(0);
    expect(eventosDeRrhh.filter((e) => e.actor?.rol === 'admin')).toEqual([]);
    const personasDelFiltro: { rol: string }[] = await rrhh.llamar('get', '/api/auditoria/personas', 200);
    expect(personasDelFiltro.filter((p) => p.rol === 'admin')).toEqual([]);
  });

  test('el Admin entra a Auditoría y sí ve su inicio de sesión (y en Reportes solo tiene esa entrada)', async ({ browser }) => {
    const contexto = await browser.newContext({ baseURL: test.info().project.use.baseURL });
    contextos.set('admin', contexto);
    paginas.set('admin', await contexto.newPage());
    vigilar('admin', pagina('admin'));
    await entrarComoAdmin(pagina('admin'));

    const inicio = new PantallaInicio(pagina('admin'));
    await inicio.esperarEntradasDeReportes(['Auditoría'], ['Panel de Gerencia']);
    const auditoria = new PantallaAuditoria(pagina('admin'));
    await auditoria.abrirDesdeMenu();
    await auditoria.filtrarPorTipo('Sesión');
    await auditoria.esperarFila('Inicio de sesión', 'Administrador');
    await capturar(pagina('admin'), 'auditoria-admin');

    // La misma consulta por la API: el Admin ve sus propios eventos de sesión.
    const admin = await SesionApi.admin(test.info().project.use.baseURL!);
    const eventos = await todosLosEventos(admin, 'tipo=sesion');
    await admin.cerrar();
    expect(eventos.filter((e) => e.actor?.rol === 'admin' && e.accion === 'login_exitoso').length).toBeGreaterThan(0);
  });

  test('Gerencia no ve "Auditoría" en Reportes y la API le responde 403', async () => {
    const inicio = new PantallaInicio(pagina('gerencia'));
    await inicio.esperarEntradasDeReportes(['Panel de Gerencia'], ['Auditoría']);
    const api = contextos.get('gerencia')!.request;
    expect((await api.get('/api/auditoria')).status()).toBe(403);
    expect((await api.get('/api/auditoria/personas')).status()).toBe(403);
  });

  test('las pantallas nuevas no dejaron errores de consola ni violaciones de CSP', async () => {
    for (const [nombre, errores] of erroresDeConsola) {
      const violacionesCsp = errores.filter((mensaje) => /Content Security Policy|Refused to/i.test(mensaje));
      expect(violacionesCsp, `violaciones de CSP de ${nombre}:\n${violacionesCsp.join('\n')}`).toEqual([]);
      const inesperados = errores.filter((mensaje) => !/status of (401|403|409)/.test(mensaje));
      expect(inesperados, `errores de consola de ${nombre}:\n${inesperados.join('\n')}`).toEqual([]);
    }
  });
});
