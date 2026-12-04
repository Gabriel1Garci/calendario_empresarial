// Prueba de punta a punta: el recorrido de la Rebanada 6 (planilla quincenal, XIII mes y recibos). El escenario se arma por la API
// (admin crea a Pilar de RRHH, a Marta colaboradora y a Gael de Gerencia; RRHH les pone salario) y, para los hechos ya decididos de
// octubre de 2026, con SQL en la base aislada de QA (ayudas/registros-pasados.ts): la API no deja registrar hechos de más de
// 60 días atrás. En el navegador: RRHH genera la quincena 1–15 oct 2026, revisa a Marta y su trazabilidad, agrega bonos, descarga el CSV
// y cierra; Marta ve su recibo en "Mis recibos" y descarga el PDF; RRHH genera la quincena siguiente y ve un ajuste tardío; RRHH genera
// la 2.ª partida del XIII mes; Gerencia no ve "Planilla". Es una sola historia en serie sobre la base compartida de QA.

import { expect, test, type Browser, type BrowserContext, type Download, type Page } from '@playwright/test';
import fs from 'node:fs';
import { crearDepartamento, crearUsuario, SesionApi } from '../ayudas/api';
import { capturar } from '../ayudas/capturas';
import { departamentoPlanilla, personasPlanilla as personas } from '../ayudas/entorno';
import { PantallaInicio, PantallaMisRecibos, PantallaPlanilla } from '../ayudas/pantallas';
import {
  completarDatosDePlanillaDeTodos,
  departamentoConFormula,
  sembrarAusenciaInjustificada,
  sembrarDepartamentoConFormula,
  sembrarHorasExtraConfirmadas,
  sembrarVacacionesAprobadas,
} from '../ayudas/registros-pasados';

test.describe.configure({ mode: 'serial' });

type Nombre = 'rrhh' | 'marta' | 'gerencia';

/** Lee un archivo descargado completo (bytes, para poder revisar el BOM y la firma del PDF). */
async function leerDescarga(descarga: Download): Promise<Buffer> {
  return fs.readFileSync(await descarga.path());
}

test.describe('Planilla: quincena, bonos, CSV, cierre, recibos, ajuste tardío y XIII mes', () => {
  const nombreMarta = `${personas.marta.nombre} ${personas.marta.apellido}`;
  const etiquetaPrimera = '1–15 oct 2026';
  const etiquetaSegunda = '16–31 oct 2026';

  const sesiones = new Map<Nombre, SesionApi>();
  const contextos = new Map<string, BrowserContext>();
  const paginas = new Map<string, Page>();
  const pagina = (nombre: Nombre) => paginas.get(nombre)!;
  const erroresDeConsola = new Map<Nombre, string[]>();

  /** Abre un navegador ya autenticado como esa persona y vigila su consola. */
  async function abrirNavegador(browser: Browser, nombre: Nombre) {
    const baseURL = test.info().project.use.baseURL;
    const contexto = await browser.newContext({ baseURL, acceptDownloads: true, storageState: await sesiones.get(nombre)!.estadoDeNavegador() });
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

  test('el admin crea a las tres personas, RRHH el departamento y los datos laborales, y se siembran los hechos de octubre', async ({ browser }) => {
    const baseURL = test.info().project.use.baseURL!;
    const admin = await SesionApi.admin(baseURL);
    await crearUsuario(admin, personas.rrhh, 'rrhh', null);
    const rrhh = await SesionApi.persona(baseURL, personas.rrhh);
    sesiones.set('rrhh', rrhh);

    const departamentoId = await crearDepartamento(rrhh, departamentoPlanilla, { porDia: 3, porHora: 3 });
    const martaId = await crearUsuario(admin, personas.marta, 'colaborador', departamentoId);
    await crearUsuario(admin, personas.gerencia, 'gerencia', null);
    await rrhh.llamar('put', `/api/empleados/${martaId}/datos-laborales`, 200, { fecha_ingreso: '2020-01-15', salario_mensual: '880' });
    await admin.cerrar();

    for (const nombre of ['marta', 'gerencia'] as const) sesiones.set(nombre, await SesionApi.persona(baseURL, personas[nombre]));

    // Hechos decididos de la primera quincena de octubre de 2026 (jueves 1 de octubre): 3 días de vacaciones, 1 ausencia y 3 h extra.
    sembrarVacacionesAprobadas(personas.marta.cedula, '2026-10-06', '2026-10-08');
    sembrarAusenciaInjustificada(personas.marta.cedula, '2026-10-12');
    sembrarHorasExtraConfirmadas(personas.marta.cedula, '2026-10-13');
    // La planilla exige salario y departamento de todas las personas activas: se completan los de las pruebas anteriores.
    completarDatosDePlanillaDeTodos();
    // Pilar (RRHH, con salario) pasa a un departamento llamado "=2+2 Pruebas": prueba la neutralización de fórmulas en el CSV.
    sembrarDepartamentoConFormula(personas.rrhh.cedula);

    for (const nombre of ['rrhh', 'marta', 'gerencia'] as const) await abrirNavegador(browser, nombre);
  });

  test('RRHH genera la quincena 1–15 oct 2026 y ve el borrador con totales y a Marta', async () => {
    const planilla = new PantallaPlanilla(pagina('rrhh'));
    await planilla.abrirDesdeMenu();
    await planilla.generarQuincena(2026, 'Octubre', 'Primera quincena');
    await planilla.esperarEtiqueta(etiquetaPrimera);
    await planilla.esperarEstado('Borrador');
    await planilla.esperarTarjetasDeTotales();
    await planilla.esperarFila(nombreMarta);
    await capturar(pagina('rrhh'), 'planilla-borrador');
  });

  test('RRHH revisa a Marta: ve sus líneas con la trazabilidad "N registros"', async () => {
    const planilla = new PantallaPlanilla(pagina('rrhh'));
    await planilla.buscar(nombreMarta);
    await planilla.abrirPersona(nombreMarta);
    for (const linea of ['Vacaciones', 'Horas extra']) await planilla.esperarTexto(new RegExp(linea));
    await planilla.esperarRegistros();
    await capturar(pagina('rrhh'), 'planilla-detalle-persona');
  });

  test('RRHH agrega un bono a Marta y se ve en su recibo', async () => {
    const planilla = new PantallaPlanilla(pagina('rrhh'));
    await planilla.agregarBono('Productividad', '50');
    await planilla.esperarTexto('Productividad');
    await planilla.esperarTexto(/Bonos/);
    await planilla.cerrarDetalle();
  });

  test('RRHH descarga el CSV: nombre fijo, BOM UTF-8, la cédula y el departamento con "=" neutralizado', async () => {
    const descarga = await new PantallaPlanilla(pagina('rrhh')).descargarCsv();
    expect(descarga.suggestedFilename()).toBe('planilla-2026-10-01.csv');
    const bytes = await leerDescarga(descarga);
    expect([...bytes.subarray(0, 3)], 'el CSV empieza con el BOM de UTF-8').toEqual([0xef, 0xbb, 0xbf]);
    const contenido = bytes.toString('utf8');
    expect(contenido).toContain(personas.marta.cedula);
    // Inyección de fórmulas: ninguna celda puede empezar con "=" (Excel la ejecutaría); se antepone una comilla.
    expect(contenido).toContain(`'${departamentoConFormula}`);
    expect(contenido).not.toMatch(/(^|[,;\n"])=2\+2/);
  });

  test('RRHH cierra la quincena con confirmación y queda "Cerrada"', async () => {
    const planilla = new PantallaPlanilla(pagina('rrhh'));
    await planilla.cerrarQuincena('¿Cerrar la quincena 1–15 oct 2026?');
    await planilla.esperarEstado('Cerrada');
    await capturar(pagina('rrhh'), 'planilla-cerrada');
  });

  test('Marta ve su recibo en "Mis recibos", lo abre y descarga el PDF', async () => {
    const recibos = new PantallaMisRecibos(pagina('marta'));
    // El menú de Marta se armó antes de que existiera el recibo: se recarga para pedir la lista de nuevo.
    await pagina('marta').reload();
    await recibos.abrirDesdeMenu();
    await expect(recibos.fila(etiquetaPrimera)).toBeVisible();
    await capturar(pagina('marta'), 'mis-recibos');
    await recibos.ver(etiquetaPrimera);
    await capturar(pagina('marta'), 'recibo-en-pantalla');

    const descarga = await recibos.descargarPdf();
    expect(descarga.suggestedFilename()).toBe(`recibo-2026-10-01-${personas.marta.cedula}.pdf`);
    const bytes = await leerDescarga(descarga);
    expect(bytes.length).toBeGreaterThan(0);
    expect(bytes.subarray(0, 4).toString('latin1'), 'el archivo es un PDF').toBe('%PDF');
  });

  test('una ausencia decidida después del cierre aparece como ajuste en la quincena siguiente (16–31 oct 2026)', async () => {
    // Un hecho de la quincena ya cerrada que se decide tarde: la planilla no reescribe lo cerrado, lo ajusta en la siguiente.
    sembrarAusenciaInjustificada(personas.marta.cedula, '2026-10-14');

    const planilla = new PantallaPlanilla(pagina('rrhh'));
    await planilla.abrirDesdeMenu();
    await planilla.generarQuincena(2026, 'Octubre', 'Segunda quincena');
    await planilla.esperarEtiqueta(etiquetaSegunda);
    await planilla.esperarEstado('Borrador');
    await planilla.buscar(nombreMarta);
    await planilla.abrirPersona(nombreMarta);
    await planilla.esperarTexto(/Ajuste de quincena anterior/);
    await capturar(pagina('rrhh'), 'planilla-ajuste-tardio');
    await planilla.cerrarDetalle();
  });

  test('RRHH abre la pestaña "XIII mes" y genera la 2.ª partida de 2026', async () => {
    const planilla = new PantallaPlanilla(pagina('rrhh'));
    await planilla.abrirDesdeMenu();
    await planilla.abrirPestana('XIII mes');
    await planilla.generarDecimo(2026, '2.ª partida');
    await planilla.esperarEtiqueta('XIII mes – 2.ª partida 2026');
    await planilla.esperarEstado('Borrador');
    await planilla.esperarFila(nombreMarta);
    await capturar(pagina('rrhh'), 'planilla-decimo');
  });

  test('Gerencia no ve el menú "Planilla" ni puede pedir recibos o planillas por la API', async () => {
    const inicio = new PantallaInicio(pagina('gerencia'));
    await expect(inicio.menu('Calendario')).toBeVisible();
    await expect(inicio.menu('Planilla')).toHaveCount(0);
    const api = contextos.get('gerencia')!.request;
    expect((await api.get('/api/planillas')).status()).toBe(403);
    expect((await api.get('/api/recibos/mios')).status()).toBe(403);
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
