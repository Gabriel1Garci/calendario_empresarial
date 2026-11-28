// Patrón Objeto de página (Page Object): una clase por pantalla, con acciones con nombre de negocio,
// para que las pruebas se lean como el recorrido manual.

import { expect, type Locator, type Page } from '@playwright/test';
import { escribirEnCampo, texto } from './campos';

export class PantallaLogin {
  constructor(private readonly pagina: Page) {}

  async abrir() {
    await this.pagina.goto('/');
    await expect(this.pagina.getByRole('button', { name: 'Iniciar sesión' })).toBeVisible();
  }

  async iniciarSesion(correo: string, contrasena: string) {
    await escribirEnCampo(this.pagina, 'Correo', correo);
    await escribirEnCampo(this.pagina, 'Contraseña', contrasena);
    await this.pagina.getByRole('button', { name: 'Iniciar sesión' }).click();
  }

  async esperarMensaje(mensaje: string | RegExp) {
    await expect(texto(this.pagina, mensaje)).toBeVisible();
  }
}

export class PantallaCambiarContrasena {
  constructor(private readonly pagina: Page) {}

  async esperarVisible() {
    await expect(texto(this.pagina, 'Cambia tu contraseña')).toBeVisible();
  }

  async cambiar(actual: string, nueva: string) {
    await escribirEnCampo(this.pagina, 'Contraseña actual', actual);
    await escribirEnCampo(this.pagina, 'Nueva contraseña', nueva);
    await escribirEnCampo(this.pagina, 'Repite la nueva contraseña', nueva);
    await this.pagina.getByRole('button', { name: 'Cambiar contraseña' }).click();
  }
}

export class PantallaInicio {
  constructor(private readonly pagina: Page) {}

  async esperarSaludo(nombre: string, rol: string) {
    await expect(texto(this.pagina, `Hola, ${nombre}`)).toBeVisible();
    // Si el rol se llama igual que el usuario (Administrador), también aparece en la barra superior:
    // el del cuerpo de la pantalla es el último.
    await expect(this.pagina.getByText(rol, { exact: true }).last()).toBeVisible();
  }

  menu(nombre: string) {
    return this.pagina.getByRole('button', { name: nombre, exact: true });
  }

  async irA(nombre: string) {
    await this.menu(nombre).click();
  }
}

export class PantallaUsuarios {
  constructor(private readonly pagina: Page) {}

  async esperarVisible() {
    await expect(this.pagina.getByRole('button', { name: 'Nuevo usuario' })).toBeVisible();
  }

  async crearUsuario(datos: { nombre: string; apellido: string; cedula: string; correo: string; rol: string; contrasena: string }) {
    await this.pagina.getByRole('button', { name: 'Nuevo usuario' }).click();
    await escribirEnCampo(this.pagina, 'Nombre', datos.nombre);
    await escribirEnCampo(this.pagina, 'Apellido', datos.apellido);
    await escribirEnCampo(this.pagina, 'Cédula', datos.cedula);
    await escribirEnCampo(this.pagina, 'Correo', datos.correo);
    await this.pagina.getByRole('button', { name: /Rol/ }).click();
    await this.pagina.getByRole('menuitem', { name: datos.rol, exact: true }).click();
    await escribirEnCampo(this.pagina, 'Contraseña inicial', datos.contrasena);
    await this.pagina.getByRole('button', { name: 'Guardar' }).click();
  }

  /** Fila de la tabla del usuario con ese correo. */
  fila(correo: string) {
    return this.pagina.getByRole('row').filter({ hasText: correo });
  }

  async esperarEstado(correo: string, estado: string) {
    await expect(this.fila(correo)).toContainText(estado);
  }

  async desbloquear(correo: string) {
    await this.fila(correo).getByRole('button', { name: 'Desbloquear' }).click();
  }

  /** RRHH y Admin: abre el diálogo de la fila, escribe la contraseña dos veces y guarda. */
  async asignarContrasenaTemporal(correo: string, contrasena: string) {
    await this.fila(correo).getByRole('button', { name: 'Contraseña temporal' }).click();
    const dialogo = this.pagina.getByRole('alertdialog');
    await escribirEnCampo(this.pagina, 'Contraseña temporal', contrasena, dialogo);
    await escribirEnCampo(this.pagina, 'Repite la contraseña', contrasena, dialogo);
    await dialogo.getByRole('button', { name: 'Guardar' }).click();
    await expect(texto(this.pagina, 'Contraseña temporal asignada. Deberá cambiarla al entrar.')).toBeVisible();
  }

  /** Vista de RRHH: la tabla carga, sin botón de alta ni acciones de gestión. */
  async esperarSoloLectura(correoConBoton: string, correoSinBoton: string) {
    await expect(this.fila(correoConBoton)).toBeVisible();
    await expect(this.pagina.getByRole('button', { name: 'Nuevo usuario' })).toHaveCount(0);
    for (const accion of ['Editar', 'Desactivar', 'Activar', 'Desbloquear']) {
      await expect(this.pagina.getByRole('button', { name: accion, exact: true })).toHaveCount(0);
    }
    await expect(this.fila(correoConBoton).getByRole('button', { name: 'Contraseña temporal' })).toBeVisible();
    await expect(this.fila(correoSinBoton).getByRole('button', { name: 'Contraseña temporal' })).toHaveCount(0);
  }

  /** Admin: abre "Editar" en la fila y cambia solo el departamento del usuario. */
  async ubicarEnDepartamento(correo: string, departamento: string) {
    await this.fila(correo).getByRole('button', { name: 'Editar', exact: true }).click();
    const dialogo = this.pagina.getByRole('alertdialog');
    await elegirEnDesplegable(this.pagina, dialogo, 'Departamento', departamento);
    await dialogo.getByRole('button', { name: 'Guardar' }).click();
    await expect(dialogo).toHaveCount(0);
  }

  async desactivar(correo: string) {
    await this.fila(correo).getByRole('button', { name: 'Desactivar' }).click();
    await this.pagina.getByRole('alertdialog').getByRole('button', { name: 'Desactivar' }).click();
  }
}

/** Abre el desplegable con esa etiqueta y elige la opción (un `menuitem`, igual que el Rol del formulario de usuarios). */
async function elegirEnDesplegable(pagina: Page, dentroDe: Locator, etiqueta: string, opcion: string) {
  await dentroDe.getByRole('button', { name: new RegExp(etiqueta) }).click();
  // Las listas largas (horas) solo construyen las opciones visibles: se rueda el menú hasta que aparezca la pedida.
  const elemento = pagina.getByRole('menuitem', { name: opcion, exact: true });
  const viewport = pagina.viewportSize() ?? { width: 1280, height: 800 };
  await pagina.mouse.move(viewport.width / 2, viewport.height / 2);
  for (const sentido of [400, -400]) {
    for (let intento = 0; intento < 25; intento++) {
      if ((await elemento.count()) > 0) {
        await elemento.click();
        return;
      }
      await pagina.mouse.wheel(0, sentido);
      await pagina.waitForTimeout(100);
    }
  }
  await elemento.click();
}

export class PantallaDepartamentos {
  constructor(private readonly pagina: Page) {}

  private get dialogo() {
    return this.pagina.getByRole('alertdialog');
  }

  async esperarVisible() {
    await expect(this.pagina.getByRole('button', { name: 'Nuevo departamento' })).toBeVisible();
  }

  async crear(nombre: string) {
    await this.pagina.getByRole('button', { name: 'Nuevo departamento' }).click();
    await escribirEnCampo(this.pagina, 'Nombre', nombre, this.dialogo);
    await this.dialogo.getByRole('button', { name: 'Guardar' }).click();
    await expect(this.dialogo).toHaveCount(0);
  }

  /** Fila de la tabla del departamento con ese nombre. */
  fila(nombre: string) {
    return this.pagina.getByRole('row').filter({ hasText: nombre });
  }

  async esperarEnFila(nombre: string, contenido: string | RegExp) {
    await expect(this.fila(nombre)).toContainText(contenido);
  }

  /** Abre el diálogo de horario y marca los días, las horas y el almuerzo; no guarda. */
  async prepararHorario(departamento: string, datos: { entrada: string; salida: string; almuerzo: number }) {
    await this.fila(departamento).getByRole('button', { name: 'Horario', exact: true }).click();
    await elegirEnDesplegable(this.pagina, this.dialogo, 'Hora de entrada', datos.entrada);
    await elegirEnDesplegable(this.pagina, this.dialogo, 'Hora de salida', datos.salida);
    await elegirEnDesplegable(this.pagina, this.dialogo, 'Almuerzo', `${datos.almuerzo}`);
  }

  async guardarDialogo() {
    await this.dialogo.getByRole('button', { name: 'Guardar' }).click();
  }

  async esperarMensajeEnDialogo(mensaje: string) {
    await expect(texto(this.pagina, mensaje)).toBeVisible();
  }

  async cancelarDialogo() {
    await this.dialogo.getByRole('button', { name: 'Cancelar' }).click();
    await expect(this.dialogo).toHaveCount(0);
  }

  async cambiarHorario(departamento: string, datos: { entrada: string; salida: string; almuerzo: number }) {
    await this.prepararHorario(departamento, datos);
    await this.guardarDialogo();
    await expect(this.dialogo).toHaveCount(0);
  }

  async cambiarLimites(departamento: string, porDia: string, porHora: string) {
    await this.fila(departamento).getByRole('button', { name: 'Límites', exact: true }).click();
    await escribirEnCampo(this.pagina, 'Límite por día', porDia, this.dialogo);
    await escribirEnCampo(this.pagina, 'Límite por hora', porHora, this.dialogo);
    await this.guardarDialogo();
    await expect(this.dialogo).toHaveCount(0);
  }

  async asignarSupervisor(departamento: string, nombreCompleto: string) {
    await this.fila(departamento).getByRole('button', { name: 'Editar', exact: true }).click();
    await elegirEnDesplegable(this.pagina, this.dialogo, 'Supervisor', nombreCompleto);
    await this.guardarDialogo();
    await expect(this.dialogo).toHaveCount(0);
  }
}

export class PantallaFeriados {
  constructor(private readonly pagina: Page) {}

  private get dialogo() {
    return this.pagina.getByRole('alertdialog');
  }

  async esperarVisible() {
    await expect(this.pagina.getByRole('button', { name: 'Agregar feriado' })).toBeVisible();
  }

  fila(nombre: string) {
    return this.pagina.getByRole('row').filter({ hasText: nombre });
  }

  /** El selector de fecha de Flutter se abre en modo calendario; se escribe la fecha en modo texto (dd/mm/aaaa). */
  async agregar(nombre: string, fecha: { dia: number; mes: number; anio: number }) {
    await this.pagina.getByRole('button', { name: 'Agregar feriado' }).click();
    await escribirEnCampo(this.pagina, 'Nombre', nombre, this.dialogo);
    await this.dialogo.getByLabel('Fecha', { exact: true }).click();
    await this.elegirFechaEnCalendario(fecha);
    await this.dialogo.getByRole('button', { name: 'Guardar' }).click();
    await expect(this.dialogo).toHaveCount(0);
  }

  private async elegirFechaEnCalendario(fecha: { dia: number; mes: number; anio: number }) {
    // El selector se abre en enero del año de la pantalla: se avanza con "Mes siguiente" hasta el mes pedido.
    const mesesDesdeEnero = fecha.mes - 1;
    for (let i = 0; i < mesesDesdeEnero; i++) {
      await this.pagina.getByRole('button', { name: /Mes siguiente|Next month/ }).click();
    }
    await this.pagina.getByRole('button', { name: new RegExp(`^${fecha.dia}, `) }).first().click();
    await this.pagina.getByRole('button', { name: /^(Aceptar|OK)$/ }).click();
  }

  async esperarEnFila(nombre: string, contenido: string | RegExp) {
    await expect(this.fila(nombre)).toContainText(contenido);
  }

  async desactivar(nombre: string) {
    await this.fila(nombre).getByRole('button', { name: 'Desactivar' }).click();
  }
}

export class PantallaCatalogos {
  constructor(private readonly pagina: Page) {}

  private get dialogo() {
    return this.pagina.getByRole('alertdialog');
  }

  async esperarVisible() {
    await expect(this.pagina.getByRole('tab', { name: 'Tipos de permiso' })).toBeVisible();
  }

  fila(nombre: string) {
    return this.pagina.getByRole('row').filter({ hasText: nombre });
  }

  /** Agrega un tipo de permiso; el interruptor "Con goce por defecto" empieza apagado (sin goce). */
  async agregarTipoPermisoSinGoce(nombre: string) {
    await this.pagina.getByRole('button', { name: 'Agregar tipo de permiso' }).click();
    await escribirEnCampo(this.pagina, 'Nombre', nombre, this.dialogo);
    await this.dialogo.getByRole('button', { name: 'Guardar' }).click();
    await expect(this.dialogo).toHaveCount(0);
  }

  async esperarEnFila(nombre: string, contenido: string | RegExp) {
    await expect(this.fila(nombre)).toContainText(contenido);
  }
}
