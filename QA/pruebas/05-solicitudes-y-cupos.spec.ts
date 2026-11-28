// Prueba de punta a punta: el recorrido de la Rebanada 2 (solicitudes y cupos). El admin crea a Raúl (RRHH), Sonia
// (supervisora), Ana y Beto; RRHH crea Operaciones con límites 1/1. Ana y Beto piden el mismo día D, Sonia aprueba las dos,
// RRHH aprueba la de Ana y la de Beto vuelve devuelta; Beto la ajusta y reenvía, y Ana cancela su vacación aprobada.
// Es una sola historia en serie, con un contexto de navegador por persona, sobre la base compartida de QA.

import { expect, test, type BrowserContext, type Page } from '@playwright/test';
import { accionesAuditadas } from '../ayudas/auditoria';
import { colaboradoraAna, colaboradorBeto, rrhhSolicitudes, supervisoraOperaciones } from '../ayudas/entorno';
import { diaLaborableDespuesDe, formatoDDMMAAAA, proximoDiaLaborable } from '../ayudas/fechas';
import {
  PantallaAprobaciones,
  PantallaCambiarContrasena,
  PantallaDepartamentos,
  PantallaInicio,
  PantallaLogin,
  PantallaMisSolicitudes,
  PantallaUsuarios,
} from '../ayudas/pantallas';
import { entrarComoAdmin } from '../ayudas/sesion';

test.describe.configure({ mode: 'serial' });

type Persona = { nombre: string; apellido: string; cedula: string; correo: string; contrasenaInicial: string; contrasenaNueva: string };

test.describe('Solicitudes y cupos: dos personas, un cupo y la devolución automática', () => {
  const dia = proximoDiaLaborable(30);
  const diaSiguiente = diaLaborableDespuesDe(dia);
  const textoDia = formatoDDMMAAAA(dia);
  const textoDiaSiguiente = formatoDDMMAAAA(diaSiguiente);
  const nombreAna = `${colaboradoraAna.nombre} ${colaboradoraAna.apellido}`;
  const nombreBeto = `${colaboradorBeto.nombre} ${colaboradorBeto.apellido}`;
  const nombresDeContextos = ['admin', 'rrhh', 'supervisora', 'ana', 'beto'] as const;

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

  test('el admin crea a RRHH, a la supervisora y a los dos colaboradores', async () => {
    await entrarComoAdmin(pagina('admin'));
    await new PantallaInicio(pagina('admin')).irA('Usuarios');
    const usuarios = new PantallaUsuarios(pagina('admin'));
    await usuarios.esperarVisible();
    for (const [persona, rol] of [
      [rrhhSolicitudes, 'Recursos Humanos'],
      [supervisoraOperaciones, 'Supervisor'],
      [colaboradoraAna, 'Colaborador'],
      [colaboradorBeto, 'Colaborador'],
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

  test('RRHH entra y crea Operaciones con límites 1 por día y 1 por hora', async () => {
    await entrar(pagina('rrhh'), rrhhSolicitudes, 'Recursos Humanos');
    await new PantallaInicio(pagina('rrhh')).irA('Departamentos');
    const departamentos = new PantallaDepartamentos(pagina('rrhh'));
    await departamentos.esperarVisible();
    await departamentos.crear('Operaciones');
    await departamentos.cambiarLimites('Operaciones', '1', '1');
    await departamentos.esperarEnFila('Operaciones', /1\s*1/);
  });

  test('el admin ubica a las cuatro personas en Operaciones', async () => {
    // La lista de departamentos de la ventana del admin es anterior a Operaciones: se recarga la ventana.
    await pagina('admin').reload();
    const usuarios = new PantallaUsuarios(pagina('admin'));
    await usuarios.esperarVisible();
    for (const persona of [rrhhSolicitudes, supervisoraOperaciones, colaboradoraAna, colaboradorBeto]) {
      await usuarios.ubicarEnDepartamento(persona.correo, 'Operaciones');
      await usuarios.esperarEstado(persona.correo, 'Operaciones');
    }
  });

  test('RRHH asigna a Sonia como supervisora de Operaciones', async () => {
    await pagina('rrhh').reload();
    await new PantallaInicio(pagina('rrhh')).irA('Departamentos');
    const departamentos = new PantallaDepartamentos(pagina('rrhh'));
    await departamentos.esperarVisible();
    await departamentos.asignarSupervisor('Operaciones', `${supervisoraOperaciones.nombre} ${supervisoraOperaciones.apellido}`);
    await departamentos.esperarEnFila('Operaciones', supervisoraOperaciones.nombre);
  });

  test('Ana pide vacaciones de un día y Beto un permiso de día "Cita médica" el mismo día', async () => {
    await entrar(pagina('ana'), colaboradoraAna, 'Colaborador');
    await new PantallaInicio(pagina('ana')).irA('Mis solicitudes');
    const solicitudesAna = new PantallaMisSolicitudes(pagina('ana'));
    await solicitudesAna.esperarVisible();
    await solicitudesAna.pedirVacacionesDeUnDia(dia);
    await solicitudesAna.esperarEstado('Vacaciones', textoDia, 'Pendiente del supervisor');

    await entrar(pagina('beto'), colaboradorBeto, 'Colaborador');
    await new PantallaInicio(pagina('beto')).irA('Mis solicitudes');
    const solicitudesBeto = new PantallaMisSolicitudes(pagina('beto'));
    await solicitudesBeto.esperarVisible();
    await solicitudesBeto.pedirPermisoDeDia('Cita médica', dia);
    await solicitudesBeto.esperarEstado('Permiso de día', textoDia, 'Pendiente del supervisor');
  });

  test('Sonia ve las dos en su bandeja, aprueba la de Beto sin goce y la de Ana', async () => {
    await entrar(pagina('supervisora'), supervisoraOperaciones, 'Supervisor');
    const bandeja = new PantallaAprobaciones(pagina('supervisora'));
    await bandeja.abrirDesdeMenu();
    await bandeja.esperarEnBandeja(nombreAna, 'Vacaciones');
    await bandeja.esperarEnBandeja(nombreBeto, 'Permiso de día');

    await bandeja.aprobar(nombreBeto, 'Permiso de día', { sinGoce: true });
    await bandeja.esperarFueraDeLaBandeja(nombreBeto, 'Permiso de día');
    await bandeja.aprobar(nombreAna, 'Vacaciones');
    await bandeja.esperarFueraDeLaBandeja(nombreAna, 'Vacaciones');
  });

  test('RRHH ve las dos en orden de llegada con el total fuera y aprueba la de Ana', async () => {
    const bandeja = new PantallaAprobaciones(pagina('rrhh'));
    await bandeja.abrirDesdeMenu();
    await bandeja.esperarEnBandeja(nombreAna, 'Vacaciones');
    await bandeja.esperarEnBandeja(nombreBeto, 'Permiso de día');
    await expect(bandeja.fila(nombreAna, 'Vacaciones').getByRole('cell').first()).toHaveText('1');
    await expect(bandeja.fila(nombreBeto, 'Permiso de día').getByRole('cell').first()).toHaveText('2');
    // Total fuera = aprobadas de día completo (0) + franja más ocupada (0) + la propia solicitud (1). Las dos están
    // pendientes de RRHH, así que ninguna cuenta a la otra: cada fila avisa exactamente "1 persona fuera".
    await expect(bandeja.fila(nombreAna, 'Vacaciones')).toContainText(`1 persona fuera el ${textoDia}`);
    await expect(bandeja.fila(nombreBeto, 'Permiso de día')).toContainText(`1 persona fuera el ${textoDia}`);

    await bandeja.aprobar(nombreAna, 'Vacaciones');
    await bandeja.esperarFueraDeLaBandeja(nombreAna, 'Vacaciones');
    // El cupo de ese día quedó lleno: la solicitud de Beto se devolvió sola y sale de la bandeja.
    await bandeja.esperarFueraDeLaBandeja(nombreBeto, 'Permiso de día');
  });

  test('Beto ve su solicitud devuelta, no puede elegir el día D y la reenvía para el día siguiente', async () => {
    const solicitudes = new PantallaMisSolicitudes(pagina('beto'));
    await pagina('beto').reload();
    await new PantallaInicio(pagina('beto')).irA('Mis solicitudes');
    await solicitudes.esperarVisible();
    await solicitudes.esperarEstado('Permiso de día', textoDia, 'Devuelta');
    await solicitudes.esperarEstado('Permiso de día', textoDia, `El día ${textoDia} ya no está disponible en tu departamento`);

    await solicitudes.abrirAjuste('Permiso de día', textoDia);
    await solicitudes.esperarDiaBloqueadoEnElCalendario(dia, diaSiguiente);
    await solicitudes.elegirNuevoDiaYReenviar(diaSiguiente);
    await solicitudes.esperarEstado('Permiso de día', textoDiaSiguiente, 'Pendiente del supervisor');
  });

  test('Ana cancela su vacación aprobada', async () => {
    const solicitudes = new PantallaMisSolicitudes(pagina('ana'));
    await pagina('ana').reload();
    await new PantallaInicio(pagina('ana')).irA('Mis solicitudes');
    await solicitudes.esperarVisible();
    await solicitudes.esperarEstado('Vacaciones', textoDia, 'Aprobada');
    await solicitudes.cancelar('Vacaciones', textoDia);
    await solicitudes.esperarEstado('Vacaciones', textoDia, 'Cancelada');
  });

  test('la auditoría registró el recorrido de solicitudes', async () => {
    const acciones = accionesAuditadas();
    for (const esperada of [
      'solicitud_creada',
      'solicitud_aprobada_supervisor',
      'solicitud_aprobada',
      'solicitud_devuelta',
      'solicitud_reenviada',
      'solicitud_cancelada',
    ]) {
      expect(acciones, `falta la acción ${esperada} en la auditoría`).toContain(esperada);
    }
  });
});
