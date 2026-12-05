// Prueba de punta a punta: el recorrido de la Rebanada 7 (panel de Gerencia). El escenario se arma por la API (el admin crea a Renata
// de RRHH, a Gustavo de Gerencia y a tres colaboradores en dos departamentos: Alicia y Dina en Panel Alfa, Bruno en Panel Beta) y,
// para los hechos ya decididos, con SQL en la base aislada de QA (ayudas/registros-pasados.ts): vacaciones de Alicia que incluyen
// hoy, un permiso de día de Bruno hoy de un tipo con nombre propio, una ausencia validada de Dina hoy, y del mes pasado una ausencia
// y una tardanza de Alicia y un permiso de día de Bruno. Lo que se prueba: Gerencia abre Reportes → Panel de Gerencia y ve a cada
// persona fuera hoy sin el nombre del tipo de permiso; al elegir el mes pasado ve el ranking (y la API da los números exactos);
// el filtro Departamento limita las secciones; RRHH también entra; un colaborador no ve "Reportes", la URL /gerencia no lo deja
// pasar y la API le responde 403. Es una sola historia en serie sobre la base compartida de QA.

import { expect, test, type Browser, type BrowserContext, type Page } from '@playwright/test';
import { crearDepartamento, crearUsuario, SesionApi } from '../ayudas/api';
import { capturar } from '../ayudas/capturas';
import { departamentosGerencia as departamentos, personasGerencia as personas, tipoDePermisoReservado } from '../ayudas/entorno';
import { diaDeMes, hoyEnPanama, mesPasadoDePanama, sumarDiasATexto } from '../ayudas/fechas';
import { PantallaInicio, PantallaPanelGerencia } from '../ayudas/pantallas';
import {
  sembrarAusenciaDecidida,
  sembrarPermisoDeDiaAprobado,
  sembrarTardanzaDecidida,
  sembrarVacacionesQueOcupanTodosLosDias,
} from '../ayudas/registros-pasados';

test.describe.configure({ mode: 'serial' });

type Nombre = 'rrhh' | 'gerencia' | 'alicia' | 'bruno' | 'dina';

test.describe('Panel de Gerencia: quién está fuera hoy, ranking del mes, filtro por departamento y acceso por rol', () => {
  const nombreCompleto = (nombre: Nombre) => `${personas[nombre].nombre} ${personas[nombre].apellido}`;
  const hoy = hoyEnPanama();
  const mesPasado = mesPasadoDePanama();

  const sesiones = new Map<Nombre, SesionApi>();
  const contextos = new Map<string, BrowserContext>();
  const paginas = new Map<string, Page>();
  const pagina = (nombre: Nombre) => paginas.get(nombre)!;
  const erroresDeConsola = new Map<Nombre, string[]>();

  /** Abre un navegador ya autenticado como esa persona y vigila su consola. */
  async function abrirNavegador(browser: Browser, nombre: Nombre) {
    const baseURL = test.info().project.use.baseURL;
    const contexto = await browser.newContext({ baseURL, storageState: await sesiones.get(nombre)!.estadoDeNavegador() });
    contextos.set(nombre, contexto);
    const nueva = await contexto.newPage();
    paginas.set(nombre, nueva);
    const errores: string[] = [];
    erroresDeConsola.set(nombre, errores);
    nueva.on('console', (mensaje) => {
      if (mensaje.type() === 'error') errores.push(mensaje.text());
    });
    nueva.on('pageerror', (error) => errores.push(`pageerror: ${error.message}`));
    await nueva.goto('/');
    await new PantallaInicio(nueva).esperarTexto(`Hola, ${personas[nombre].nombre}`);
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

  test('el admin crea a las cinco personas, RRHH los dos departamentos, y se siembran los hechos de hoy y del mes pasado', async ({ browser }) => {
    const baseURL = test.info().project.use.baseURL!;
    const admin = await SesionApi.admin(baseURL);
    await crearUsuario(admin, personas.rrhh, 'rrhh', null);
    const rrhh = await SesionApi.persona(baseURL, personas.rrhh);
    sesiones.set('rrhh', rrhh);

    const alfaId = await crearDepartamento(rrhh, departamentos.alfa, { porDia: 3, porHora: 3 });
    const betaId = await crearDepartamento(rrhh, departamentos.beta, { porDia: 3, porHora: 3 });
    await crearUsuario(admin, personas.gerencia, 'gerencia', null);
    await crearUsuario(admin, personas.alicia, 'colaborador', alfaId);
    await crearUsuario(admin, personas.dina, 'colaborador', alfaId);
    await crearUsuario(admin, personas.bruno, 'colaborador', betaId);
    await admin.cerrar();
    for (const nombre of ['gerencia', 'alicia', 'bruno', 'dina'] as const) sesiones.set(nombre, await SesionApi.persona(baseURL, personas[nombre]));

    // Hoy: vacaciones de Alicia (tres días antes y después), permiso de día de Bruno y ausencia validada de Dina.
    sembrarVacacionesQueOcupanTodosLosDias(personas.alicia.cedula, sumarDiasATexto(hoy, -3), sumarDiasATexto(hoy, 3));
    sembrarPermisoDeDiaAprobado(personas.bruno.cedula, hoy, tipoDePermisoReservado);
    sembrarAusenciaDecidida(personas.dina.cedula, hoy, 'justificada');
    // Mes pasado: una ausencia y una tardanza de 15 minutos de Alicia, y un permiso de día de Bruno.
    sembrarAusenciaDecidida(personas.alicia.cedula, diaDeMes(mesPasado, 10), 'injustificada');
    sembrarTardanzaDecidida(personas.alicia.cedula, diaDeMes(mesPasado, 11), 15);
    sembrarPermisoDeDiaAprobado(personas.bruno.cedula, diaDeMes(mesPasado, 12), tipoDePermisoReservado);

    for (const nombre of ['rrhh', 'gerencia', 'alicia'] as const) await abrirNavegador(browser, nombre);
  });

  test('Gerencia abre Reportes → Panel de Gerencia y ve a cada persona fuera hoy, sin el nombre del tipo de permiso', async () => {
    const inicio = new PantallaInicio(pagina('gerencia'));
    // Su menú: Inicio, Calendario y Reportes con una sola entrada (el panel; la auditoría no es suya).
    await expect(inicio.menu('Calendario')).toBeVisible();
    await inicio.esperarEntradasDeReportes(['Panel de Gerencia'], ['Auditoría']);

    const panel = new PantallaPanelGerencia(pagina('gerencia'));
    await panel.abrirDesdeMenu();
    // Cada persona en su lista y su departamento dentro de la sección "Fuera hoy".
    await panel.esperarEnListaDeFueraHoy(departamentos.alfa, 'Vacaciones', nombreCompleto('alicia'));
    await panel.esperarEnListaDeFueraHoy(departamentos.beta, 'Permisos', nombreCompleto('bruno'));
    await panel.esperarEnListaDeFueraHoy(departamentos.alfa, 'Ausencias', nombreCompleto('dina'));
    await panel.esperarTexto(departamentos.alfa);
    await panel.esperarTexto(departamentos.beta);
    await panel.esperarSecciones();
    // El nombre del tipo de permiso no existe para Gerencia: ni en la pantalla ni (abajo) en la respuesta de la API.
    await panel.esperarSinTexto(new RegExp(tipoDePermisoReservado));
    await capturar(pagina('gerencia'), 'panel-gerencia');
  });

  test('la API del panel dice quién está en cada lista de hoy, sin tipo de permiso, y da el ranking exacto del mes pasado', async () => {
    const gerencia = sesiones.get('gerencia')!;
    const hoyPanel = await gerencia.llamar('get', '/api/gerencia/panel', 200);
    expect(hoyPanel.hoy).toBe(hoy);
    const grupo = (departamento: string) => hoyPanel.fuera_hoy.find((g: any) => g.departamento.nombre === departamento);
    const nombres = (lista: any[]) => lista.map((p) => p.nombre_completo);
    expect(nombres(grupo(departamentos.alfa).vacaciones)).toContain(nombreCompleto('alicia'));
    expect(nombres(grupo(departamentos.alfa).ausencias)).toContain(nombreCompleto('dina'));
    expect(nombres(grupo(departamentos.beta).permisos)).toContain(nombreCompleto('bruno'));
    expect(JSON.stringify(hoyPanel)).not.toContain(tipoDePermisoReservado);

    const delMesPasado = await gerencia.llamar('get', `/api/gerencia/panel?anio=${mesPasado.anio}&mes=${mesPasado.mes}`, 200);
    const fila = (quien: Nombre) => delMesPasado.ranking.find((r: any) => r.persona.nombre_completo === nombreCompleto(quien));
    expect(fila('alicia')).toMatchObject({ ausencias_injustificadas: 1, ausencias_justificadas: 0, tardanzas: 1, minutos_tardanza: 15 });
    expect(fila('alicia').departamento.nombre).toBe(departamentos.alfa);
    expect(fila('bruno')).toMatchObject({ dias_permiso: '1.00', ausencias_injustificadas: 0, tardanzas: 0 });
    // Dina solo tiene hechos de hoy: no está en el ranking del mes pasado.
    expect(fila('dina')).toBeUndefined();
    expect(JSON.stringify(delMesPasado)).not.toContain(tipoDePermisoReservado);
  });

  test('al elegir el mes pasado, el ranking muestra a Alicia y a Bruno, y "Fuera hoy" no cambia', async () => {
    const panel = new PantallaPanelGerencia(pagina('gerencia'));
    await panel.elegirPeriodo(mesPasado);
    await panel.esperarTexto('Ranking por persona');
    await expect(panel.filaDelRanking(nombreCompleto('alicia')).first()).toBeVisible();
    await expect(panel.filaDelRanking(nombreCompleto('bruno')).first()).toBeVisible();
    // El período solo mueve el ranking y las horas extra: Dina (ausencia de hoy) no está en el ranking del mes pasado...
    await expect(panel.filaDelRanking(nombreCompleto('dina'))).toHaveCount(0);
    // ...pero sigue fuera hoy.
    await panel.esperarTexto(nombreCompleto('dina'));
    await capturar(pagina('gerencia'), 'panel-gerencia-mes-pasado');
  });

  test('el filtro Departamento limita las secciones y "Todos los departamentos" las devuelve', async () => {
    const panel = new PantallaPanelGerencia(pagina('gerencia'));
    await panel.elegirDepartamento(departamentos.beta);
    await panel.esperarTexto(nombreCompleto('bruno'));
    await panel.esperarSinTexto(nombreCompleto('alicia'));
    await panel.esperarSinTexto(nombreCompleto('dina'));
    await capturar(pagina('gerencia'), 'panel-gerencia-filtro-beta');

    await panel.elegirDepartamento(departamentos.alfa);
    await panel.esperarTexto(nombreCompleto('alicia'));
    await panel.esperarTexto(nombreCompleto('dina'));
    await panel.esperarSinTexto(nombreCompleto('bruno'));

    await panel.elegirDepartamento('Todos los departamentos');
    await panel.esperarTexto(nombreCompleto('bruno'));
    await panel.esperarTexto(nombreCompleto('alicia'));
  });

  test('RRHH también tiene el panel (y la auditoría) en Reportes y ve a las personas fuera hoy', async () => {
    const inicio = new PantallaInicio(pagina('rrhh'));
    await inicio.esperarEntradasDeReportes(['Panel de Gerencia', 'Auditoría'], []);
    const panel = new PantallaPanelGerencia(pagina('rrhh'));
    await panel.abrirDesdeMenu();
    for (const quien of ['alicia', 'bruno', 'dina'] as const) await panel.esperarTexto(nombreCompleto(quien));
    await panel.esperarSinTexto(new RegExp(tipoDePermisoReservado));
  });

  test('un colaborador no ve "Reportes", la URL /gerencia lo devuelve al inicio y la API del panel le responde 403', async () => {
    const alicia = pagina('alicia');
    const inicio = new PantallaInicio(alicia);
    await expect(inicio.menu('Reportes')).toHaveCount(0);

    await alicia.goto('/gerencia');
    await inicio.esperarSaludo(personas.alicia.nombre, 'Colaborador');
    await expect(alicia.getByText('Fuera hoy').or(alicia.getByLabel('Fuera hoy'))).toHaveCount(0);
    await expect(inicio.menu('Reportes')).toHaveCount(0);

    const api = contextos.get('alicia')!.request;
    expect((await api.get('/api/gerencia/panel')).status()).toBe(403);
    expect((await api.get('/api/auditoria')).status()).toBe(403);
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
