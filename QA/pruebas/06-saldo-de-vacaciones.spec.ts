// Prueba de punta a punta: el recorrido de la Rebanada 3 (saldo de vacaciones). El admin crea a Rita (RRHH), Berta
// (supervisora) y Leo (colaborador, sin fecha de ingreso); RRHH registra la fecha de ingreso de Leo (hoy - 110 días: 10 días
// acumulados); Leo pide 15 días y ve que quedaría en -5; Berta y Rita aprueban; RRHH le ajusta +12.5 y Leo cancela.
// Es una sola historia en serie, con un contexto de navegador por persona, sobre la base compartida de QA.

import { expect, test, type BrowserContext, type Page } from '@playwright/test';
import { accionesAuditadas } from '../ayudas/auditoria';
import { colaboradorLeo, rrhhSaldo, supervisoraBodega } from '../ayudas/entorno';
import { formatoDDMMAAAA, haceDias, rangoDeVacaciones } from '../ayudas/fechas';
import {
  PantallaAprobaciones,
  PantallaCambiarContrasena,
  PantallaDepartamentos,
  PantallaEmpleados,
  PantallaInicio,
  PantallaLogin,
  PantallaMisSolicitudes,
  PantallaUsuarios,
} from '../ayudas/pantallas';
import { entrarComoAdmin } from '../ayudas/sesion';

test.describe.configure({ mode: 'serial' });

type Persona = { nombre: string; apellido: string; cedula: string; correo: string; contrasenaInicial: string; contrasenaNueva: string };

test.describe('Saldo de vacaciones: ingreso, advertencia de saldo negativo, ajuste y cancelación', () => {
  const { inicio: desde, fin: hasta } = rangoDeVacaciones(15, 30);
  const textoDesde = formatoDDMMAAAA(desde);
  const fechaDeIngreso = haceDias(110);
  const advertencia = 'Saldo actual: 10. Solicita: 15. Quedaría en −5.';
  const nombreLeo = `${colaboradorLeo.nombre} ${colaboradorLeo.apellido}`;
  const nombresDeContextos = ['admin', 'rrhh', 'supervisora', 'leo'] as const;

  const contextos = new Map<string, BrowserContext>();
  const paginas = new Map<string, Page>();
  const pagina = (nombre: (typeof nombresDeContextos)[number]) => paginas.get(nombre)!;

  /** Entra como la persona (primer ingreso: cambia la contraseña inicial por la definitiva). */
  async function entrar(paginaDePersona: Page, persona: Persona, rol: string) {
    const login = new PantallaLogin(paginaDePersona);
    await login.abrir();
    await login.iniciarSesion(persona.correo, persona.contrasenaInicial);
    const cambio = new PantallaCambiarContrasena(paginaDePersona);
    await cambio.esperarVisible();
    await cambio.cambiar(persona.contrasenaInicial, persona.contrasenaNueva);
    await new PantallaInicio(paginaDePersona).esperarSaludo(persona.nombre, rol);
  }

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

  test('el admin crea a RRHH, a la supervisora y al colaborador, sin fecha de ingreso', async () => {
    await entrarComoAdmin(pagina('admin'));
    await new PantallaInicio(pagina('admin')).irA('Usuarios');
    const usuarios = new PantallaUsuarios(pagina('admin'));
    await usuarios.esperarVisible();
    for (const [persona, rol] of [
      [rrhhSaldo, 'Recursos Humanos'],
      [supervisoraBodega, 'Supervisor'],
      [colaboradorLeo, 'Colaborador'],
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

  test('RRHH entra y crea Bodega con límites 2 por día y 2 por hora', async () => {
    await entrar(pagina('rrhh'), rrhhSaldo, 'Recursos Humanos');
    await new PantallaInicio(pagina('rrhh')).irA('Departamentos');
    const departamentos = new PantallaDepartamentos(pagina('rrhh'));
    await departamentos.esperarVisible();
    await departamentos.crear('Bodega');
    await departamentos.cambiarLimites('Bodega', '2', '2');
    await departamentos.esperarEnFila('Bodega', /2\s*2/);
  });

  test('el admin ubica a las tres personas en Bodega', async () => {
    await pagina('admin').reload();
    const usuarios = new PantallaUsuarios(pagina('admin'));
    await usuarios.esperarVisible();
    for (const persona of [rrhhSaldo, supervisoraBodega, colaboradorLeo]) {
      await usuarios.ubicarEnDepartamento(persona.correo, 'Bodega');
      await usuarios.esperarEstado(persona.correo, 'Bodega');
    }
  });

  test('RRHH asigna a Berta como supervisora de Bodega', async () => {
    await pagina('rrhh').reload();
    await new PantallaInicio(pagina('rrhh')).irA('Departamentos');
    const departamentos = new PantallaDepartamentos(pagina('rrhh'));
    await departamentos.esperarVisible();
    await departamentos.asignarSupervisor('Bodega', `${supervisoraBodega.nombre} ${supervisoraBodega.apellido}`);
    await departamentos.esperarEnFila('Bodega', supervisoraBodega.nombre);
  });

  test('Leo entra y Mi portal le avisa que Recursos Humanos aún no registra su fecha de ingreso', async () => {
    await entrar(pagina('leo'), colaboradorLeo, 'Colaborador');
    const inicio = new PantallaInicio(pagina('leo'));
    await inicio.esperarTexto('Mi portal');
    await inicio.esperarTexto('Recursos Humanos aún no registra tu fecha de ingreso: todavía no acumulas días.');
    await inicio.esperarTarjeta('Disponibles', '0');
    await inicio.esperarTarjeta('Acumulados', '0');
  });

  test('RRHH registra la fecha de ingreso de Leo (hace 110 días) desde Empleados', async () => {
    const empleados = new PantallaEmpleados(pagina('rrhh'));
    await empleados.abrirDesdeMenu();
    await empleados.buscar(colaboradorLeo.cedula);
    await empleados.esperarEnFila(colaboradorLeo.cedula, nombreLeo);
    await empleados.registrarFechaDeIngreso(colaboradorLeo.cedula, fechaDeIngreso);
    await empleados.esperarEnFila(colaboradorLeo.cedula, formatoDDMMAAAA(fechaDeIngreso));
  });

  test('Leo ve 10 días disponibles, pide 15 de vacaciones y ve que quedaría en −5', async () => {
    const inicio = new PantallaInicio(pagina('leo'));
    await inicio.recargarYVolverAlPortal();
    await inicio.esperarTarjeta('Disponibles', '10');
    const solicitudes = new PantallaMisSolicitudes(pagina('leo'));
    await solicitudes.prepararVacaciones(desde, hasta);
    await solicitudes.esperarAdvertenciaEnElFormulario(advertencia);
    // La advertencia no bloquea: se envía igual.
    await solicitudes.enviarFormulario();
    await inicio.esperarTarjeta('En trámite', '15');
  });

  test('Berta ve la advertencia de saldo en su bandeja y aprueba', async () => {
    await entrar(pagina('supervisora'), supervisoraBodega, 'Supervisor');
    const bandeja = new PantallaAprobaciones(pagina('supervisora'));
    await bandeja.abrirDesdeMenu();
    await bandeja.esperarEnBandeja(nombreLeo, 'Vacaciones');
    await bandeja.esperarSaldoEnFila(nombreLeo, 'Vacaciones', advertencia);
    await bandeja.aprobar(nombreLeo, 'Vacaciones', { advertenciaDeSaldo: advertencia });
    await bandeja.esperarFueraDeLaBandeja(nombreLeo, 'Vacaciones');
  });

  test('RRHH ve la advertencia de saldo en su bandeja y da la aprobación final', async () => {
    const bandeja = new PantallaAprobaciones(pagina('rrhh'));
    await bandeja.abrirDesdeMenu();
    await bandeja.esperarEnBandeja(nombreLeo, 'Vacaciones');
    await bandeja.esperarSaldoEnFila(nombreLeo, 'Vacaciones', advertencia);
    await bandeja.aprobar(nombreLeo, 'Vacaciones', { advertenciaDeSaldo: advertencia });
    await bandeja.esperarFueraDeLaBandeja(nombreLeo, 'Vacaciones');
  });

  test('el portal de Leo muestra −5 disponibles y 15 tomados', async () => {
    const inicio = new PantallaInicio(pagina('leo'));
    await inicio.recargarYVolverAlPortal();
    await inicio.esperarTarjeta('Disponibles', '-5');
    await inicio.esperarTarjeta('Tomados', '15');
    await inicio.esperarTarjeta('En trámite', '0');
  });

  test('RRHH ajusta +12.5 días a Leo con motivo y el historial se ve en su portal', async () => {
    const empleados = new PantallaEmpleados(pagina('rrhh'));
    await empleados.abrirDesdeMenu();
    await empleados.buscar(colaboradorLeo.cedula);
    await empleados.esperarEnFila(colaboradorLeo.cedula, nombreLeo);
    await empleados.ajustarSaldo(colaboradorLeo.cedula, '+12.5', 'Compensación por feriado trabajado', 'Quedará en 7.5 días.');

    const inicio = new PantallaInicio(pagina('leo'));
    await inicio.recargarYVolverAlPortal();
    await inicio.esperarTarjeta('Disponibles', '7.5');
    await inicio.esperarTexto('Incluye ajustes de RRHH: +12.5 días.');
    await inicio.esperarTexto('Ajustes de saldo');
    await inicio.esperarTexto(/\+12\.5 días · Compensación por feriado trabajado/);
  });

  test('Leo cancela su vacación aprobada y recupera los 15 días: 22.5 disponibles', async () => {
    const solicitudes = new PantallaMisSolicitudes(pagina('leo'));
    await solicitudes.abrirDesdeMenu();
    await solicitudes.esperarEstado('Vacaciones', textoDesde, 'Aprobada');
    await solicitudes.cancelar('Vacaciones', textoDesde);
    await solicitudes.esperarEstado('Vacaciones', textoDesde, 'Cancelada');

    const inicio = new PantallaInicio(pagina('leo'));
    await inicio.irA('Inicio');
    await inicio.esperarTarjeta('Disponibles', '22.5');
    await inicio.esperarTarjeta('Tomados', '0');
  });

  test('la auditoría registró la fecha de ingreso y el ajuste de saldo', async () => {
    const acciones = accionesAuditadas();
    for (const esperada of ['usuario_editado', 'saldo_ajustado', 'solicitud_creada', 'solicitud_aprobada', 'solicitud_cancelada']) {
      expect(acciones, `falta la acción ${esperada} en la auditoría`).toContain(esperada);
    }
  });
});
