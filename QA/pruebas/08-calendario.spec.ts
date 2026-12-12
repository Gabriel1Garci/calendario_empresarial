// Prueba de punta a punta: el recorrido de la Rebanada 4 (calendario). Los datos se preparan por la API: el admin crea a Rubén
// (RRHH), a Silvia (supervisora de Logística), a Camila, Darío y Elena (Logística), a Fabio (otro departamento) y a Gloria
// (Gerencia); Camila tiene vacaciones con un fin de semana en medio y Elena un permiso por horas "Incapacidad CSS" el primer día.
// Lo de pantalla se prueba en el navegador, con un contexto por persona: quién ve qué (y quién ve el motivo), mes y semana,
// el filtro de RRHH, Mi portal, el Admin sin calendario y que cancelar las vacaciones las saca del calendario.
// Es una sola historia en serie sobre la base compartida de QA.

import { expect, test, type Browser, type BrowserContext, type Page } from '@playwright/test';
import { aprobarEnDosPasos, crearDepartamento, crearUsuario, idDelTipoDePermiso, SesionApi } from '../ayudas/api';
import { texto } from '../ayudas/campos';
import { capturar } from '../ayudas/capturas';
import { departamentosCalendario as departamentos, personasCalendario as personas } from '../ayudas/entorno';
import { formatoAAAAMMDD, formatoDDMMAAAA, primerDiaDeLaSemana, proximoDiaLaborable, rangoDeVacaciones, sumarDias } from '../ayudas/fechas';
import { PantallaCalendario, PantallaInicio, PantallaMisSolicitudes, TarjetaDisponibilidad } from '../ayudas/pantallas';
import { entrarComoAdmin } from '../ayudas/sesion';

test.describe.configure({ mode: 'serial' });

type Nombre = 'rrhh' | 'supervisora' | 'camila' | 'dario' | 'elena' | 'fabio' | 'gerencia';

test.describe('Calendario: quién está fuera, con privacidad por rol', () => {
  // Vacaciones de Camila: 8 días calendario, de día laborable a día laborable, así que siempre incluyen un sábado y un domingo.
  const { inicio: inicioVacaciones, fin: finVacaciones } = rangoDeVacaciones(8, 40);
  const sabado = primerDiaDeLaSemana(6, inicioVacaciones, finVacaciones)!;
  const domingo = primerDiaDeLaSemana(0, inicioVacaciones, finVacaciones)!;
  const diaDespues = sumarDias(finVacaciones, 1);
  // El permiso de Elena cae el primer día de las vacaciones: ese día hay dos personas fuera.
  const diaDelPermiso = inicioVacaciones;
  // Las vacaciones propias de RRHH, lejos de las demás.
  const diaDeRrhh = proximoDiaLaborable(75);
  const permisoVisible = /Permiso · 09:00 – 11:00/;
  const nombreCamila = `${personas.camila.nombre} ${personas.camila.apellido}`;
  const nombreElena = `${personas.elena.nombre} ${personas.elena.apellido}`;

  const sesiones = new Map<Nombre, SesionApi>();
  const contextos = new Map<string, BrowserContext>();
  const paginas = new Map<string, Page>();
  const pagina = (nombre: Nombre | 'admin') => paginas.get(nombre)!;
  const calendario = new Map<string, PantallaCalendario>();
  /** Pantalla Calendario de esa persona (se crea una vez: recuerda en qué mes está). */
  const pantallaDe = (nombre: Nombre) => {
    if (!calendario.has(nombre)) calendario.set(nombre, new PantallaCalendario(pagina(nombre)));
    return calendario.get(nombre)!;
  };

  let logisticaId = 0;
  let soporteId = 0;
  /** Cuerpos de las respuestas de /api/calendario que recibió el navegador de Darío (para revisar que no viaja el motivo). */
  const respuestasDeDario: Promise<string>[] = [];

  /** Rango de la consulta a la API: un día antes y uno después de las vacaciones. */
  const consulta = (extra = '') =>
    `/api/calendario?desde=${formatoAAAAMMDD(sumarDias(inicioVacaciones, -1))}&hasta=${formatoAAAAMMDD(sumarDias(finVacaciones, 1))}${extra}`;

  /** Abre un navegador ya autenticado como esa persona (sus cookies salen de su sesión de la API). */
  async function abrirNavegador(browser: Browser, nombre: Nombre) {
    const baseURL = test.info().project.use.baseURL;
    const contexto = await browser.newContext({ baseURL, storageState: await sesiones.get(nombre)!.estadoDeNavegador() });
    contextos.set(nombre, contexto);
    const nueva = await contexto.newPage();
    paginas.set(nombre, nueva);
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

  test('el admin crea a las siete personas, RRHH los departamentos, y se aprueban unas vacaciones y un permiso', async ({ browser }) => {
    const baseURL = test.info().project.use.baseURL!;
    const admin = await SesionApi.admin(baseURL);
    const rrhhId = await crearUsuario(admin, personas.rrhh, 'rrhh', null);
    const rrhh = await SesionApi.persona(baseURL, personas.rrhh);
    sesiones.set('rrhh', rrhh);

    logisticaId = await crearDepartamento(rrhh, departamentos.logistica, { porDia: 3, porHora: 3 });
    soporteId = await crearDepartamento(rrhh, departamentos.soporte, { porDia: 3, porHora: 3 });
    const administracionId = await crearDepartamento(rrhh, departamentos.administracion, { porDia: 1, porHora: 1 });
    await admin.llamar('put', `/api/usuarios/${rrhhId}`, 200, { departamento_id: administracionId });

    const supervisoraId = await crearUsuario(admin, personas.supervisora, 'supervisor', logisticaId);
    for (const persona of [personas.camila, personas.dario, personas.elena]) await crearUsuario(admin, persona, 'colaborador', logisticaId);
    await crearUsuario(admin, personas.fabio, 'colaborador', soporteId);
    await crearUsuario(admin, personas.gerencia, 'gerencia', null);
    await rrhh.llamar('put', `/api/departamentos/${logisticaId}`, 200, { nombre: departamentos.logistica, supervisor_id: supervisoraId });
    await admin.cerrar();

    for (const nombre of ['supervisora', 'camila', 'dario', 'elena', 'fabio', 'gerencia'] as const) {
      sesiones.set(nombre, await SesionApi.persona(baseURL, personas[nombre]));
    }

    const vacaciones = await sesiones.get('camila')!.llamar('post', '/api/solicitudes', 201, {
      tipo: 'vacaciones',
      fecha_inicio: formatoAAAAMMDD(inicioVacaciones),
      fecha_fin: formatoAAAAMMDD(finVacaciones),
    });
    const tipoPermisoId = await idDelTipoDePermiso(rrhh, 'Incapacidad CSS');
    const permiso = await sesiones.get('elena')!.llamar('post', '/api/solicitudes', 201, {
      tipo: 'permiso_horas',
      tipo_permiso_id: tipoPermisoId,
      fecha_inicio: formatoAAAAMMDD(diaDelPermiso),
      hora_inicio: '09:00',
      hora_fin: '11:00',
    });
    for (const solicitud of [vacaciones, permiso]) await aprobarEnDosPasos(solicitud.id, sesiones.get('supervisora')!, rrhh);

    for (const nombre of ['rrhh', 'supervisora', 'camila', 'dario', 'elena', 'fabio', 'gerencia'] as const) await abrirNavegador(browser, nombre);
    pagina('dario').on('response', (respuesta) => {
      if (respuesta.url().includes('/api/calendario')) respuestasDeDario.push(respuesta.text().catch(() => ''));
    });
  });

  test('Darío (compañero) ve las vacaciones, el sábado y el domingo ocupados y Permiso sin el motivo', async () => {
    const dario = pantallaDe('dario');
    await dario.abrirDesdeMenu();
    await dario.esperarSinFiltro();
    // El primer día hay dos personas fuera (Camila y Elena); el resto de las vacaciones, una; después, nadie.
    await dario.esperarDia(diaDelPermiso, '2 personas fuera');
    await capturar(pagina('dario'), 'calendario-mes-colaborador');
    await capturar(pagina('dario'), 'calendario-mes-390px', 390);
    await dario.esperarDia(sabado, '1 persona fuera');
    await dario.esperarDia(domingo, '1 persona fuera');
    await dario.esperarDia(finVacaciones, '1 persona fuera');
    await dario.esperarDia(diaDespues, 'nadie fuera');

    const detalle = await dario.abrirDia(diaDelPermiso);
    await detalle.esperarTexto('2 personas fuera');
    await detalle.esperarTexto(nombreCamila);
    await detalle.esperarTexto(nombreElena);
    await detalle.esperarTexto(permisoVisible);
    await detalle.esperarTexto('Vacaciones');
    // Con la lista ya cargada, el motivo no está: ni "Motivo:" ni el nombre del tipo de permiso.
    await detalle.esperarSinTexto(/Motivo:/);
    await detalle.esperarSinTexto(/Incapacidad/);
    // Un solo departamento: no se repite el nombre en cada persona.
    await detalle.esperarSinTexto(departamentos.logistica);
    await capturar(pagina('dario'), 'dialogo-del-dia');
    await detalle.cerrar();
  });

  test('el detalle del día se ve al lado en la pantalla Calendario', async () => {
    // Reutiliza la pantalla Calendario de Darío tal como la dejó la prueba anterior (la suite es serial); abrirDia
    // navega al mes del día por sí sola, así que no depende del mes que haya quedado visible.
    const dario = pantallaDe('dario');
    const detalle = await dario.abrirDia(diaDelPermiso);
    // A 1280 px la pantalla Calendario tiene lugar para el panel: muestra quién está fuera y no abre ningún diálogo.
    await detalle.esperarTexto(nombreCamila);
    await detalle.esperarTexto(nombreElena);
  });

  test('el motivo no viaja en la respuesta de la API para el compañero, pero sí para Silvia y RRHH', async () => {
    // Lo que el navegador de Darío recibió en toda su sesión.
    const recibidas = await Promise.all(respuestasDeDario);
    expect(recibidas.length).toBeGreaterThan(0);
    expect(recibidas.some((cuerpo) => cuerpo.includes(nombreElena)), 'la respuesta incluye a Elena').toBe(true);
    for (const cuerpo of recibidas) expect(cuerpo).not.toContain('Incapacidad');

    // Y la misma consulta hecha directo.
    const deDario = await contextos.get('dario')!.request.get(consulta());
    expect(deDario.status()).toBe(200);
    const textoDario = await deDario.text();
    expect(textoDario).not.toContain('Incapacidad');
    const eventoDeElena = (JSON.parse(textoDario).eventos as any[]).find((evento) => evento.persona.nombre_completo === nombreElena);
    expect(eventoDeElena.tipo_permiso).toBeNull();
    expect(eventoDeElena.es_mio).toBe(false);

    // Control positivo: con el mismo rango, la supervisora asignada y RRHH sí reciben el motivo (así se sabe que, de viajar, aparecería).
    for (const nombre of ['supervisora', 'rrhh'] as const) {
      const respuesta = await contextos.get(nombre)!.request.get(consulta());
      expect(respuesta.status()).toBe(200);
      expect(await respuesta.text(), `${nombre} debería recibir el motivo`).toContain('Incapacidad CSS');
    }
    // Gerencia ve toda la empresa, pero sin el motivo.
    const deGerencia = await contextos.get('gerencia')!.request.get(consulta());
    expect(deGerencia.status()).toBe(200);
    const textoGerencia = await deGerencia.text();
    expect(textoGerencia).toContain(nombreElena);
    expect(textoGerencia).not.toContain('Incapacidad');
  });

  test('la semana de Darío muestra quiénes están fuera y a qué horas', async () => {
    const dario = pantallaDe('dario');
    // Se toca el primer día (queda como "último día tocado") y se pasa a Semana: se abre la semana de ese día.
    const detalle = await dario.abrirDia(diaDelPermiso);
    await detalle.cerrar();
    await dario.verSemana();
    await expect(dario.boton(diaDelPermiso, new RegExp(`2 personas fuera: .*${nombreCamila}, Vacaciones`))).toBeVisible();
    await expect(dario.boton(diaDelPermiso, new RegExp(`2 personas fuera: .*${nombreElena}, Permiso 09:00 – 11:00`))).toBeVisible();
    await capturar(pagina('dario'), 'calendario-semana');
  });

  test('Silvia (su supervisora) y Elena (la propia) ven el motivo del permiso', async () => {
    for (const nombre of ['supervisora', 'elena'] as const) {
      const calendarioDePersona = pantallaDe(nombre);
      await calendarioDePersona.abrirDesdeMenu();
      const detalle = await calendarioDePersona.abrirDia(diaDelPermiso);
      await detalle.esperarTexto('2 personas fuera');
      await detalle.esperarTexto(nombreElena);
      await detalle.esperarTexto(permisoVisible);
      await detalle.esperarTexto('Motivo: Incapacidad CSS');
      await detalle.cerrar();
    }
  });

  test('Fabio, de otro departamento, no ve nada de Logística y la API le niega pedirlo', async () => {
    const fabio = pantallaDe('fabio');
    await fabio.abrirDesdeMenu();
    await fabio.esperarDia(diaDelPermiso, 'nadie fuera');
    await fabio.esperarDia(sabado, 'nadie fuera');

    const propio = await contextos.get('fabio')!.request.get(consulta());
    expect(propio.status()).toBe(200);
    expect((await propio.json()).eventos).toEqual([]);

    // Cambiando departamento_id en la URL: 403 y sin datos (también para Darío con Soporte).
    for (const [nombre, ajeno] of [['fabio', logisticaId], ['dario', soporteId]] as const) {
      const respuesta = await contextos.get(nombre)!.request.get(consulta(`&departamento_id=${ajeno}`));
      expect(respuesta.status(), `${nombre} pidiendo otro departamento`).toBe(403);
      const cuerpo = await respuesta.text();
      expect(cuerpo).not.toContain('eventos');
      expect(cuerpo).not.toContain(nombreCamila);
    }
  });

  test('RRHH ve toda la empresa con el motivo y filtra por departamento', async () => {
    const rrhh = pantallaDe('rrhh');
    await rrhh.abrirDesdeMenu();
    await rrhh.esperarDia(diaDelPermiso, '2 personas fuera');
    await capturar(pagina('rrhh'), 'calendario-mes-rrhh-empresa');
    await rrhh.esperarDia(sabado, '1 persona fuera');

    const detalle = await rrhh.abrirDia(diaDelPermiso);
    await detalle.esperarTexto(nombreCamila);
    await detalle.esperarTexto(nombreElena);
    await detalle.esperarTexto('Motivo: Incapacidad CSS');
    // Toda la empresa: cada persona trae su departamento.
    await detalle.esperarTexto(departamentos.logistica);
    await detalle.cerrar();

    await rrhh.filtrarPorDepartamento(departamentos.soporte);
    await rrhh.esperarDia(diaDelPermiso, 'nadie fuera');
    await rrhh.filtrarPorDepartamento(departamentos.logistica);
    await rrhh.esperarDia(diaDelPermiso, '2 personas fuera');
    await rrhh.filtrarPorDepartamento('Toda la empresa');
    await rrhh.esperarDia(diaDelPermiso, '2 personas fuera');
  });

  test('Gerencia ve toda la empresa sin motivos y no tiene otras pantallas', async () => {
    const gerencia = pantallaDe('gerencia');
    await gerencia.abrirDesdeMenu();
    await gerencia.esperarDia(diaDelPermiso, '2 personas fuera');
    const detalle = await gerencia.abrirDia(diaDelPermiso);
    await detalle.esperarTexto(nombreElena);
    await detalle.esperarTexto(permisoVisible);
    await detalle.esperarSinTexto(/Motivo:/);
    await detalle.esperarSinTexto(/Incapacidad/);
    await detalle.esperarTexto(departamentos.logistica);
    await detalle.cerrar();

    const inicio = new PantallaInicio(pagina('gerencia'));
    for (const menu of ['Usuarios', 'Mis solicitudes', 'Aprobaciones', 'Organización']) await expect(inicio.menu(menu)).toHaveCount(0);
  });

  test('el Admin no tiene calendario: sin menú, 403 en la API y la URL lo devuelve al inicio', async ({ browser }) => {
    const contexto = await browser.newContext({ baseURL: test.info().project.use.baseURL });
    contextos.set('admin', contexto);
    paginas.set('admin', await contexto.newPage());
    await entrarComoAdmin(pagina('admin'));
    const inicio = new PantallaInicio(pagina('admin'));
    await expect(inicio.menu('Usuarios')).toBeVisible();
    await expect(inicio.menu('Calendario')).toHaveCount(0);

    expect((await contexto.request.get(consulta())).status()).toBe(403);

    await pagina('admin').goto('/calendario');
    await inicio.esperarSaludo('Administrador', 'Administrador');
    // La pantalla es Inicio, no el calendario. (Al recargar, la barra de direcciones se queda en /calendario: es el comportamiento actual del enrutador.)
    await expect(inicio.menu('Calendario')).toHaveCount(0);
    await expect(texto(pagina('admin'), 'Quién está fuera y cuándo')).toHaveCount(0);
  });

  test('en Mi portal Darío ve la disponibilidad del equipo y "Ver calendario completo" lo lleva al calendario; atrás vuelve al inicio', async () => {
    const inicio = new PantallaInicio(pagina('dario'));
    await inicio.irA('Inicio');
    await inicio.esperarTexto('Mi portal');
    const tarjeta = new TarjetaDisponibilidad(pagina('dario'));
    await tarjeta.esperarVisible();
    await tarjeta.esperarDia(diaDelPermiso, '2 personas fuera');
    await tarjeta.esperarDia(sabado, '1 persona fuera');
    await capturar(pagina('dario'), 'mi-portal');
    // En Inicio, a 1280 px, tocar un día abre el diálogo (no el panel).
    const detalleDeInicio = await tarjeta.abrirDia(diaDelPermiso);
    await detalleDeInicio.esperarTexto(nombreElena);
    await detalleDeInicio.cerrar();

    await tarjeta.verCalendarioCompleto();
    await expect(pagina('dario')).toHaveURL(/\/calendario$/);
    await pagina('dario').goBack();
    await inicio.esperarTexto('Mi portal');
    await expect(pagina('dario')).toHaveURL(/\/$/);
  });

  test('RRHH crea vacaciones propias desde Mi portal: nacen aprobadas y la tarjeta se actualiza sola', async () => {
    const inicio = new PantallaInicio(pagina('rrhh'));
    await inicio.irA('Inicio');
    await inicio.esperarTexto('Mi portal');
    const tarjeta = new TarjetaDisponibilidad(pagina('rrhh'));
    await tarjeta.esperarVisible();
    await tarjeta.esperarDia(diaDeRrhh, 'nadie fuera');

    // Sin recargar la página: el formulario se abre en Mi portal y, al enviar, la tarjeta pide los datos de nuevo.
    await new PantallaMisSolicitudes(pagina('rrhh')).pedirVacacionesDeUnDia(diaDeRrhh);
    await expect(tarjeta.boton(diaDeRrhh, '1 persona fuera')).toBeVisible();

    const mias: any[] = await (await contextos.get('rrhh')!.request.get('/api/solicitudes/mias')).json();
    const solicitud = mias.find((s) => s.fecha_inicio === formatoAAAAMMDD(diaDeRrhh));
    expect(solicitud.estado).toBe('aprobada');
  });

  test('al cancelar las vacaciones de Camila desaparecen del calendario (el permiso de Elena se queda)', async () => {
    const solicitudes = new PantallaMisSolicitudes(pagina('camila'));
    await solicitudes.abrirDesdeMenu();
    await solicitudes.esperarEstado('Vacaciones', formatoDDMMAAAA(inicioVacaciones), 'Aprobada');
    await solicitudes.cancelar('Vacaciones', formatoDDMMAAAA(inicioVacaciones));
    await solicitudes.esperarEstado('Vacaciones', formatoDDMMAAAA(inicioVacaciones), 'Cancelada');

    const dario = pantallaDe('dario');
    await dario.abrirDesdeMenu();
    await dario.esperarDia(sabado, 'nadie fuera');
    await dario.esperarDia(domingo, 'nadie fuera');
    await dario.esperarDia(diaDelPermiso, '1 persona fuera');
    const detalle = await dario.abrirDia(diaDelPermiso);
    await detalle.esperarTexto(nombreElena);
    await detalle.esperarSinTexto(nombreCamila);
    await detalle.cerrar();
  });
});
