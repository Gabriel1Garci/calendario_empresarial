// Prueba de punta a punta: el recorrido de la Rebanada 5 (ausencias, tardanzas y horas extra). El escenario se arma por la API:
// el admin crea a Hilda (RRHH), a Samanta (supervisora de Mantenimiento), a Paola y a Mauro (colaboradores) y a Gonzalo (Gerencia);
// RRHH le pone a Paola fecha de ingreso antigua y salario 880. En el navegador, con un contexto por persona: Paola registra una
// ausencia y RRHH la justifica; RRHH le registra una tardanza como injustificada y no deja otra el mismo día; Paola registra horas
// extra que pasan de las 18:00, Samanta ve el desglose y aprueba, RRHH confirma, y otro registro se rechaza con su motivo; Mauro
// ve la ausencia sin el motivo y nada de la tardanza ni de las horas extra; Gerencia no tiene "Registros"; RRHH solo tiene
// "Ausencias y tardanzas". Las fechas son días laborables ya pasados (la app solo registra hechos ocurridos).
// Es una sola historia en serie sobre la base compartida de QA.

import { expect, test, type Browser, type BrowserContext, type Page } from '@playwright/test';
import { crearDepartamento, crearUsuario, SesionApi } from '../ayudas/api';
import { accionesEnNombreDe, accionesHechasPor, consultarBase } from '../ayudas/auditoria';
import { texto } from '../ayudas/campos';
import { capturar } from '../ayudas/capturas';
import { departamentoIncidencias, personasIncidencias as personas } from '../ayudas/entorno';
import { formatoAAAAMMDD, formatoDDMMAAAA, sumarDias, ultimosDiasLaborablesPasados } from '../ayudas/fechas';
import {
  DialogoDesgloseDeHorasExtra,
  PantallaCalendario,
  PantallaHorasExtra,
  PantallaIncidencias,
  PantallaInicio,
  PestanasDeAprobaciones,
} from '../ayudas/pantallas';

test.describe.configure({ mode: 'serial' });

type Nombre = 'rrhh' | 'supervisora' | 'paola' | 'mauro' | 'gerencia';

test.describe('Ausencias, tardanzas y horas extra: registro, validación y privacidad', () => {
  // Cuatro días laborables distintos, del más reciente al más antiguo: nunca se mezclan dos registros en el mismo día.
  const [diaDeHorasRechazadas, diaDeHorasExtra, diaDeTardanza, diaDeAusencia] = ultimosDiasLaborablesPasados(4);
  const textoAusencia = formatoDDMMAAAA(diaDeAusencia);
  const textoTardanza = formatoDDMMAAAA(diaDeTardanza);
  const textoHorasExtra = formatoDDMMAAAA(diaDeHorasExtra);
  const textoHorasRechazadas = formatoDDMMAAAA(diaDeHorasRechazadas);

  const nombrePaola = `${personas.paola.nombre} ${personas.paola.apellido}`;
  const nombreHilda = `${personas.rrhh.nombre} ${personas.rrhh.apellido}`;
  // Un motivo fácil de rastrear: si aparece donde no debe, la prueba lo encuentra.
  const motivoDeLaAusencia = 'Cita medica privada QA';
  const motivoDeLaTardanza = 'Choque en la autopista QA';
  const motivoDelRechazo = 'No estaban autorizadas por la jefatura';

  const sesiones = new Map<Nombre, SesionApi>();
  const contextos = new Map<string, BrowserContext>();
  const paginas = new Map<string, Page>();
  const pagina = (nombre: Nombre) => paginas.get(nombre)!;
  const erroresDeConsola = new Map<Nombre, string[]>();
  /** Cuerpos de las respuestas de /api/calendario que recibió el navegador de Mauro (para revisar que no viaja el motivo). */
  const respuestasDeMauro: Promise<string>[] = [];
  const calendarios = new Map<Nombre, PantallaCalendario>();
  const calendarioDe = (nombre: Nombre) => {
    if (!calendarios.has(nombre)) calendarios.set(nombre, new PantallaCalendario(pagina(nombre)));
    return calendarios.get(nombre)!;
  };

  /** Rango de la consulta a la API: un día antes de la ausencia y uno después de las horas extra más recientes. */
  const consulta = () =>
    `/api/calendario?desde=${formatoAAAAMMDD(sumarDias(diaDeAusencia, -1))}&hasta=${formatoAAAAMMDD(sumarDias(diaDeHorasRechazadas, 1))}`;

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

  /** Recarga la pantalla actual (la app conserva la ruta) y espera a que la barra de menú vuelva a estar. */
  async function recargar(paginaDePersona: Page) {
    await paginaDePersona.reload();
    await expect(new PantallaInicio(paginaDePersona).menu('Inicio')).toBeVisible();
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

  test('el admin crea a las cinco personas, RRHH el departamento y los datos laborales de Paola', async ({ browser }) => {
    const baseURL = test.info().project.use.baseURL!;
    const admin = await SesionApi.admin(baseURL);
    await crearUsuario(admin, personas.rrhh, 'rrhh', null);
    const rrhh = await SesionApi.persona(baseURL, personas.rrhh);
    sesiones.set('rrhh', rrhh);

    const departamentoId = await crearDepartamento(rrhh, departamentoIncidencias, { porDia: 3, porHora: 3 });
    const supervisoraId = await crearUsuario(admin, personas.supervisora, 'supervisor', departamentoId);
    const paolaId = await crearUsuario(admin, personas.paola, 'colaborador', departamentoId);
    await crearUsuario(admin, personas.mauro, 'colaborador', departamentoId);
    await crearUsuario(admin, personas.gerencia, 'gerencia', null);
    await rrhh.llamar('put', `/api/departamentos/${departamentoId}`, 200, { nombre: departamentoIncidencias, supervisor_id: supervisoraId });
    // Un departamento nuevo nace con su horario vigente desde hoy, y la app solo registra hechos de días que ya tenían
    // horario: se adelanta su vigencia (solo en la base de QA) al mismo 2026-01-01 del departamento precargado de RRHH.
    // El horario por defecto ya es el de oficina: lunes a viernes, 08:00 a 17:00.
    consultarBase(`UPDATE horarios_base SET vigente_desde = '2026-01-01' WHERE departamento_id = ${Number(departamentoId)}`);
    // Los datos que hacen falta para ver montos en el desglose.
    await rrhh.llamar('put', `/api/empleados/${paolaId}/datos-laborales`, 200, { fecha_ingreso: '2020-01-15', salario_mensual: '880' });
    await admin.cerrar();

    for (const nombre of ['supervisora', 'paola', 'mauro', 'gerencia'] as const) {
      sesiones.set(nombre, await SesionApi.persona(baseURL, personas[nombre]));
    }
    for (const nombre of ['rrhh', 'supervisora', 'paola', 'mauro', 'gerencia'] as const) await abrirNavegador(browser, nombre);
    pagina('mauro').on('response', (respuesta) => {
      if (respuesta.url().includes('/api/calendario')) respuestasDeMauro.push(respuesta.text().catch(() => ''));
    });
  });

  test('Paola registra una ausencia y queda por validar', async () => {
    const incidencias = new PantallaIncidencias(pagina('paola'));
    await incidencias.abrirDesdeMenu();
    await incidencias.llenarAusencia(diaDeAusencia, motivoDeLaAusencia);
    await capturar(pagina('paola'), 'incidencias-formulario-colaboradora');
    await incidencias.registrar();
    await incidencias.esperarMensaje('Registro guardado.');
    await incidencias.esperarEstado('Ausencia', textoAusencia, 'Por validar');
    await incidencias.esperarEstado('Ausencia', textoAusencia, motivoDeLaAusencia);
    await capturar(pagina('paola'), 'incidencias-historial-colaboradora');
  });

  test('RRHH ve la ausencia en su pestaña con el contador, la justifica y el contador baja', async () => {
    const rrhh = pagina('rrhh');
    await new PantallaInicio(rrhh).irA('Aprobaciones');
    const pestanas = new PestanasDeAprobaciones(rrhh);
    await pestanas.esperarPestanas(['Vacaciones y permisos', 'Horas extra', 'Ausencias y tardanzas']);
    await pestanas.esperarContador('Ausencias y tardanzas', 1);
    await pestanas.abrir('Ausencias y tardanzas');
    await pestanas.esperarFila(nombrePaola, textoAusencia);
    await capturar(rrhh, 'bandeja-ausencias-rrhh');
    await pestanas.decidir(nombrePaola, textoAusencia, 'Justificada');
    await pestanas.esperarContador('Ausencias y tardanzas', 0);
    await pestanas.esperarSinFila(nombrePaola);
  });

  test('Paola ve su ausencia como Justificada', async () => {
    const paola = pagina('paola');
    await recargar(paola);
    const incidencias = new PantallaIncidencias(paola);
    await incidencias.abrirDesdeMenu();
    await incidencias.esperarEstado('Ausencia', textoAusencia, 'Justificada');
  });

  test('RRHH registra una tardanza de Paola como injustificada y no deja otra el mismo día', async () => {
    const rrhh = pagina('rrhh');
    const incidencias = new PantallaIncidencias(rrhh);
    await incidencias.abrirDesdeMenu();
    await incidencias.registrarPara(personas.paola.cedula, nombrePaola);
    await incidencias.elegirDecision('Injustificada');
    await incidencias.llenarTardanza(diaDeTardanza, '08:45', motivoDeLaTardanza);
    await capturar(rrhh, 'incidencias-formulario-rrhh');
    await incidencias.registrar();
    await incidencias.esperarMensaje('Registro guardado.');

    // Otra incidencia de Paola el mismo día: la API la rechaza y la pantalla muestra el error.
    await incidencias.registrarPara(personas.paola.cedula, nombrePaola);
    await incidencias.elegirDecision('Justificada');
    await incidencias.llenarTardanza(diaDeTardanza, '09:15', 'Otro intento QA');
    await incidencias.registrar();
    await incidencias.esperarMensaje('Ya hay una incidencia registrada para esa persona en esas fechas.');
  });

  test('Paola ve la tardanza de 45 minutos como injustificada, registrada por RRHH', async () => {
    const paola = pagina('paola');
    await recargar(paola);
    const incidencias = new PantallaIncidencias(paola);
    await incidencias.abrirDesdeMenu();
    for (const esperado of ['45 min', 'Injustificada', nombreHilda, '08:45']) {
      await incidencias.esperarEstado('Tardanza', textoTardanza, esperado);
    }
    // Solo hay una tardanza ese día: el segundo intento no se guardó.
    await expect(incidencias.fila('Tardanza', textoTardanza)).toHaveCount(1);
  });

  test('Paola registra horas extra que pasan las 18:00 y otras que luego se rechazan', async () => {
    const horasExtra = new PantallaHorasExtra(pagina('paola'));
    await horasExtra.abrirDesdeMenu();
    await horasExtra.llenar(diaDeHorasExtra, '17:00', '20:00', 'Cierre de inventario QA');
    await horasExtra.esperarTotal('3 h');
    await capturar(pagina('paola'), 'horas-extra-formulario');
    await horasExtra.registrar();
    await horasExtra.esperarMensaje('Registro guardado.');
    await horasExtra.esperarEstado(textoHorasExtra, 'Pendiente de supervisor');

    await horasExtra.llenar(diaDeHorasRechazadas, '17:00', '18:00', 'Pedido urgente QA');
    await horasExtra.esperarTotal('1 h');
    await horasExtra.registrar();
    await horasExtra.esperarMensaje('Registro guardado.');
    await horasExtra.esperarEstado(textoHorasExtra, 'Pendiente de supervisor');
    await horasExtra.esperarEstado(textoHorasRechazadas, 'Pendiente de supervisor');
  });

  test('Samanta (supervisora) ve el desglose con recargos y monto, aprueba un registro y rechaza el otro con motivo', async () => {
    const supervisora = pagina('supervisora');
    await new PantallaInicio(supervisora).irA('Aprobaciones');
    const pestanas = new PestanasDeAprobaciones(supervisora);
    // La supervisora no ve la pestaña de ausencias y tardanzas: eso es solo de RRHH.
    await pestanas.esperarPestanas(['Vacaciones y permisos', 'Horas extra']);
    await pestanas.esperarContador('Horas extra', 2);
    await pestanas.abrir('Horas extra');
    await pestanas.esperarFila(nombrePaola, textoHorasExtra);
    await pestanas.esperarFila(nombrePaola, textoHorasRechazadas);

    const desglose = await DialogoDesgloseDeHorasExtra.abrirDesde(supervisora, pestanas.fila(nombrePaola, textoHorasExtra));
    await desglose.esperarFila('17:00 – 18:00', 'Diurno', 'Laborable', /1\.25/);
    await desglose.esperarFila('18:00 – 20:00', 'Nocturno', 'Laborable', /1\.5/);
    await desglose.esperarFila('Total', /3(\.0+)? h/, /B\/\. 21\.25/);
    await capturar(supervisora, 'horas-extra-desglose');
    await desglose.cerrar();

    await capturar(supervisora, 'bandeja-horas-extra-supervisora');
    await pestanas.decidir(nombrePaola, textoHorasExtra, 'Aprobar');
    await pestanas.esperarSinFila(nombrePaola, textoHorasExtra);
    await pestanas.rechazar(nombrePaola, textoHorasRechazadas, motivoDelRechazo);
    await pestanas.esperarContador('Horas extra', 0);
  });

  test('Paola ve las horas extra aprobadas por Samanta y las rechazadas con su motivo', async () => {
    const paola = pagina('paola');
    await recargar(paola);
    const horasExtra = new PantallaHorasExtra(paola);
    await horasExtra.abrirDesdeMenu();
    await horasExtra.esperarEstado(textoHorasExtra, 'Pendiente de RRHH');
    await horasExtra.esperarEstado(textoHorasRechazadas, 'Rechazada');
    await horasExtra.esperarEstado(textoHorasRechazadas, motivoDelRechazo);
    await capturar(paola, 'horas-extra-historial');
  });

  test('RRHH ve el desglose con montos en su pestaña, confirma, y Paola ve el registro confirmado', async () => {
    const rrhh = pagina('rrhh');
    await new PantallaInicio(rrhh).irA('Aprobaciones');
    const pestanas = new PestanasDeAprobaciones(rrhh);
    await pestanas.esperarContador('Horas extra', 1);
    await pestanas.abrir('Horas extra');
    await pestanas.esperarFila(nombrePaola, textoHorasExtra);
    const desglose = await DialogoDesgloseDeHorasExtra.abrirDesde(rrhh, pestanas.fila(nombrePaola, textoHorasExtra));
    await desglose.esperarFila('Nocturno', 'Laborable', /1\.5/,/B\/\. 1[0-9]\.[0-9]+/);
    await desglose.esperarFila('Total', /B\/\. 21\.25/);
    await desglose.cerrar();
    await capturar(rrhh, 'bandeja-horas-extra-rrhh');
    await pestanas.decidir(nombrePaola, textoHorasExtra, 'Confirmar');
    await pestanas.esperarContador('Horas extra', 0);

    const paola = pagina('paola');
    await recargar(paola);
    const horasExtra = new PantallaHorasExtra(paola);
    await horasExtra.abrirDesdeMenu();
    await horasExtra.esperarEstado(textoHorasExtra, 'Confirmada');
    const desgloseDePaola = await DialogoDesgloseDeHorasExtra.abrirDesde(paola, horasExtra.fila(textoHorasExtra));
    await desgloseDePaola.esperarFila('Total', /B\/\. 21\.25/);
    await desgloseDePaola.cerrar();
  });

  test('Paola ve en el calendario "Mi ausencia" y el diálogo del día con su motivo', async () => {
    const paola = calendarioDe('paola');
    await paola.abrirDesdeMenu();
    const dialogo = await paola.abrirDia(diaDeAusencia);
    await dialogo.esperarTexto(nombrePaola);
    await dialogo.esperarTexto('Ausencia');
    await dialogo.esperarTexto(`Motivo: ${motivoDeLaAusencia}`);
    await capturar(pagina('paola'), 'calendario-dialogo-ausencia-propia');
    await dialogo.cerrar();
    await paola.verSemana();
    await expect(paola.boton(diaDeAusencia, /1 persona fuera: Mi ausencia/)).toBeVisible();
    await capturar(pagina('paola'), 'calendario-semana-ausencia-propia');
  });

  test('Mauro (compañero) ve Ausencia sin el motivo, y no ve la tardanza ni las horas extra', async () => {
    // El navegador de Mauro cargó la disponibilidad del equipo al entrar, antes de que existiera la ausencia: se recarga.
    await recargar(pagina('mauro'));
    const mauro = calendarioDe('mauro');
    await mauro.abrirDesdeMenu();
    await mauro.esperarDia(diaDeAusencia, '1 persona fuera');
    const dialogo = await mauro.abrirDia(diaDeAusencia);
    await dialogo.esperarTexto(nombrePaola);
    await dialogo.esperarTexto('Ausencia');
    await dialogo.esperarSinTexto(/Motivo:/);
    await dialogo.esperarSinTexto(/Cita medica/);
    await capturar(pagina('mauro'), 'calendario-dialogo-ausencia-companero');
    await dialogo.cerrar();
    // El motivo no aparece en ninguna parte de la página (ni como texto ni como etiqueta de accesibilidad).
    await expect(texto(pagina('mauro'), /Cita medica/)).toHaveCount(0);

    // Los otros días de Paola, para el compañero, no tienen nada.
    await mauro.esperarDia(diaDeTardanza, 'nadie fuera');
    await mauro.esperarDia(diaDeHorasExtra, 'nadie fuera');
    await mauro.verSemana();
    await expect(mauro.boton(diaDeHorasExtra, 'nadie fuera')).toBeVisible();
  });

  test('la respuesta de /api/calendario no lleva el motivo para Mauro, pero sí para Samanta y RRHH', async () => {
    // Lo que el navegador de Mauro recibió en toda su sesión.
    const recibidas = await Promise.all(respuestasDeMauro);
    expect(recibidas.length).toBeGreaterThan(0);
    expect(recibidas.some((cuerpo) => cuerpo.includes(nombrePaola)), 'la respuesta incluye a Paola').toBe(true);
    for (const cuerpo of recibidas) expect(cuerpo).not.toContain('Cita medica');

    // Y la misma consulta hecha directo: solo el evento de la ausencia, sin motivo.
    const deMauro = await contextos.get('mauro')!.request.get(consulta());
    expect(deMauro.status()).toBe(200);
    const textoMauro = await deMauro.text();
    expect(textoMauro).not.toContain('Cita medica');
    expect(textoMauro).not.toContain(motivoDeLaTardanza);
    const eventosMauro = JSON.parse(textoMauro).eventos as any[];
    expect(eventosMauro.map((evento) => evento.tipo).sort()).toEqual(['ausencia']);
    expect(eventosMauro[0].motivo ?? null).toBeNull();

    // Control positivo: con el mismo rango, la supervisora asignada y RRHH sí reciben el motivo y las demás cosas de Paola.
    for (const nombre of ['supervisora', 'rrhh'] as const) {
      const respuesta = await contextos.get(nombre)!.request.get(consulta());
      expect(respuesta.status()).toBe(200);
      const cuerpo = await respuesta.text();
      expect(cuerpo, `${nombre} debería recibir el motivo`).toContain('Cita medica');
      const tipos = (JSON.parse(cuerpo).eventos as any[]).map((evento) => evento.tipo);
      expect(tipos, `${nombre} debería ver la tardanza y las horas extra`).toEqual(expect.arrayContaining(['ausencia', 'tardanza', 'horas_extra']));
    }
  });

  test('Gerencia no tiene Registros y RRHH solo tiene Ausencias y tardanzas (y no entra a Horas extra)', async () => {
    const inicioGerencia = new PantallaInicio(pagina('gerencia'));
    await expect(inicioGerencia.menu('Calendario')).toBeVisible();
    await expect(inicioGerencia.menu('Registros')).toHaveCount(0);
    expect(
      (await contextos.get('gerencia')!.request.post('/api/horas-extra', { data: { inicio: '2026-01-05T17:00', fin: '2026-01-05T18:00' }, headers: { 'X-Gestio': '1' } })).status(),
    ).toBe(403);

    const rrhh = pagina('rrhh');
    const inicioRrhh = new PantallaInicio(rrhh);
    await inicioRrhh.irA('Inicio');
    await inicioRrhh.esperarTexto('Mi portal');
    await inicioRrhh.menu('Registros').click();
    await expect(rrhh.getByRole('menuitem', { name: 'Ausencias y tardanzas', exact: true })).toBeVisible();
    await expect(rrhh.getByRole('menuitem', { name: 'Horas extra', exact: true })).toHaveCount(0);
    await rrhh.keyboard.press('Escape');
    await expect(rrhh.getByRole('menuitem', { name: 'Ausencias y tardanzas', exact: true })).toHaveCount(0);

    // Por la URL tampoco: la app lo devuelve al inicio, y la API le niega registrar horas extra.
    await rrhh.goto('/horas-extra');
    await inicioRrhh.esperarSaludo(personas.rrhh.nombre, 'Recursos Humanos');
    await expect(texto(rrhh, 'Nuevo registro')).toHaveCount(0);
    expect(
      (await contextos.get('rrhh')!.request.post('/api/horas-extra', { data: { inicio: '2026-01-05T17:00', fin: '2026-01-05T18:00' }, headers: { 'X-Gestio': '1' } })).status(),
    ).toBe(403);
  });

  test('las pantallas nuevas no dejaron errores de consola ni violaciones de CSP', async () => {
    for (const [nombre, errores] of erroresDeConsola) {
      const violacionesCsp = errores.filter((mensaje) => /Content Security Policy|Refused to/i.test(mensaje));
      expect(violacionesCsp, `violaciones de CSP de ${nombre}:\n${violacionesCsp.join('\n')}`).toEqual([]);
      // El 409 del segundo registro de RRHH se provocó a propósito; un 401 al abrir sin sesión es normal.
      const inesperados = errores.filter((mensaje) => !/status of (401|409)/.test(mensaje));
      expect(inesperados, `errores de consola de ${nombre}:\n${inesperados.join('\n')}`).toEqual([]);
    }
  });

  test('la auditoría guarda a RRHH y a Paola, y que RRHH actuó en nombre de ella', async () => {
    const deRrhh = accionesHechasPor(personas.rrhh.correo);
    for (const esperada of ['incidencia_decidida', 'incidencia_registrada', 'horas_extra_confirmadas']) {
      expect(deRrhh, `falta ${esperada} hecha por RRHH`).toContain(esperada);
    }
    const dePaola = accionesHechasPor(personas.paola.correo);
    for (const esperada of ['incidencia_registrada', 'horas_extra_registradas']) {
      expect(dePaola, `falta ${esperada} hecha por Paola`).toContain(esperada);
    }
    const deSupervisora = accionesHechasPor(personas.supervisora.correo);
    for (const esperada of ['horas_extra_aprobadas_supervisor', 'horas_extra_rechazadas']) {
      expect(deSupervisora, `falta ${esperada} hecha por la supervisora`).toContain(esperada);
    }
    // La tardanza que RRHH registró para Paola guarda también a Paola como la persona afectada.
    expect(accionesEnNombreDe(personas.paola.correo)).toContain('incidencia_registrada');
  });
});
