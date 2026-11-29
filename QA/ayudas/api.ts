// Patrón Ayudante de prueba: prepara datos llamando a la API real (sin pasar por pantallas) con una sesión por persona.
// Las pantallas se prueban en las pruebas; aquí solo se arma el escenario. Nunca se imprimen contraseñas.

import { expect, request, type APIRequestContext, type APIResponse } from '@playwright/test';
import { adminContrasenaInicial, adminContrasenaNueva, adminCorreo } from './entorno';

type Persona = { nombre: string; apellido: string; cedula: string; correo: string; contrasenaInicial: string; contrasenaNueva: string };

/** Una sesión de la API: guarda la cookie de la persona y manda siempre la cabecera anti-CSRF. */
export class SesionApi {
  constructor(readonly contexto: APIRequestContext) {}

  /** Entra con esa contraseña; si la API exige cambiarla (primer ingreso), pone la nueva. Devuelve null si el login falla. */
  static async iniciar(baseURL: string, correo: string, contrasena: string, contrasenaNueva?: string): Promise<SesionApi | null> {
    const contexto = await request.newContext({ baseURL, extraHTTPHeaders: { 'X-Gestio': '1' } });
    const respuesta = await contexto.post('/api/auth/login', { data: { correo, contrasena } });
    if (!respuesta.ok()) {
      await contexto.dispose();
      return null;
    }
    const usuario = await respuesta.json();
    if (usuario.debe_cambiar_contrasena && contrasenaNueva) {
      const cambio = await contexto.post('/api/auth/cambiar-contrasena', { data: { actual: contrasena, nueva: contrasenaNueva } });
      expect(cambio.status(), 'cambio de contraseña inicial').toBe(204);
    }
    return new SesionApi(contexto);
  }

  /** El admin: usa la contraseña definitiva y, si aún no existe en esta base, la cambia. */
  static async admin(baseURL: string): Promise<SesionApi> {
    const ya = await SesionApi.iniciar(baseURL, adminCorreo(), adminContrasenaNueva);
    if (ya) return ya;
    const primera = await SesionApi.iniciar(baseURL, adminCorreo(), adminContrasenaInicial(), adminContrasenaNueva);
    if (!primera) throw new Error('No se pudo entrar como admin por la API.');
    return primera;
  }

  /** Una persona nueva: entra con su contraseña inicial y la cambia por la definitiva. */
  static async persona(baseURL: string, persona: Persona): Promise<SesionApi> {
    const sesion = await SesionApi.iniciar(baseURL, persona.correo, persona.contrasenaInicial, persona.contrasenaNueva);
    if (!sesion) throw new Error(`No se pudo entrar por la API como ${persona.correo}.`);
    return sesion;
  }

  /** Llama a la API y exige el estado esperado (si no coincide, el error muestra la ruta y la respuesta). */
  async llamar(metodo: 'get' | 'post' | 'put', ruta: string, estadoEsperado: number, cuerpo?: object): Promise<any> {
    const respuesta: APIResponse = await this.contexto[metodo](ruta, cuerpo === undefined ? {} : { data: cuerpo });
    const texto = await respuesta.text();
    expect(respuesta.status(), `${metodo.toUpperCase()} ${ruta}: ${texto}`).toBe(estadoEsperado);
    return texto ? JSON.parse(texto) : null;
  }

  /** El storageState (cookies) de la sesión, para abrir un navegador ya autenticado como esta persona. */
  async estadoDeNavegador() {
    return this.contexto.storageState();
  }

  async cerrar() {
    await this.contexto.dispose();
  }
}

/** El admin crea al usuario (rol como lo recibe la API: "rrhh", "supervisor", "colaborador"...). Devuelve su id. */
export async function crearUsuario(admin: SesionApi, persona: Persona, rol: string, departamentoId: number | null): Promise<number> {
  const creado = await admin.llamar('post', '/api/usuarios', 201, {
    nombre: persona.nombre,
    apellido: persona.apellido,
    cedula: persona.cedula,
    correo: persona.correo,
    rol,
    departamento_id: departamentoId,
    contrasena_inicial: persona.contrasenaInicial,
  });
  return creado.id;
}

/** RRHH crea un departamento con esos límites (por día y por hora). Devuelve su id. */
export async function crearDepartamento(rrhh: SesionApi, nombre: string, limites: { porDia: number; porHora: number }): Promise<number> {
  const creado = await rrhh.llamar('post', '/api/departamentos', 201, { nombre });
  await rrhh.llamar('put', `/api/departamentos/${creado.id}/limites`, 200, { limite_por_dia: limites.porDia, limite_por_hora: limites.porHora });
  return creado.id;
}

/** Id de un tipo de permiso del catálogo precargado. */
export async function idDelTipoDePermiso(sesion: SesionApi, nombre: string): Promise<number> {
  const tipos: { id: number; nombre: string }[] = await sesion.llamar('get', '/api/catalogos/tipos-permiso', 200);
  const tipo = tipos.find((t) => t.nombre === nombre);
  if (!tipo) throw new Error(`No existe el tipo de permiso "${nombre}".`);
  return tipo.id;
}

/** Aprueba una solicitud como lo haría su supervisor y luego RRHH (dos aprobaciones). */
export async function aprobarEnDosPasos(solicitudId: number, supervisor: SesionApi, rrhh: SesionApi) {
  await supervisor.llamar('post', `/api/solicitudes/${solicitudId}/aprobar-supervisor`, 200, {});
  await rrhh.llamar('post', `/api/solicitudes/${solicitudId}/aprobar-rrhh`, 200, {});
}
