// Patrón Objeto de página (Page Object): una clase por pantalla, con acciones con nombre de negocio,
// para que las pruebas se lean como el recorrido manual.

import { expect, type Page } from '@playwright/test';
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

  async desactivar(correo: string) {
    await this.fila(correo).getByRole('button', { name: 'Desactivar' }).click();
    await this.pagina.getByRole('alertdialog').getByRole('button', { name: 'Desactivar' }).click();
  }
}
