// Patrón Objeto de página (Page Object): una clase por pantalla, con acciones con nombre de negocio,
// para que las pruebas se lean como el recorrido manual.

import { expect, type Locator, type Page } from '@playwright/test';
import { escribirEnCampo, texto } from './campos';
import { mesesEntre, nombreDelMes, tituloDelMes } from './fechas';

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

  /** Tarjeta del portal por su etiqueta accesible ("Disponibles: 10 días"); `dias` admite "-5", "−5" o "-5.00". */
  async esperarTarjeta(etiqueta: string, dias: string) {
    const numero = dias.replace('-', '[-−]').replace('.', '\\.');
    await expect(texto(this.pagina, new RegExp(`^${etiqueta}: ${numero}(\\.0+)? días$`))).toBeVisible();
  }

  async esperarTexto(contenido: string | RegExp) {
    await expect(texto(this.pagina, contenido)).toBeVisible();
  }

  /** Recarga la pantalla actual y vuelve a Inicio para que Mi portal pida el saldo de nuevo. */
  async recargarYVolverAlPortal() {
    await this.pagina.reload();
    await this.esperarTexto('Mi portal');
  }

  /** `.first()`: "Mis solicitudes" y "Aprobaciones" están en la barra y también como acciones rápidas de Mi portal. */
  menu(nombre: string) {
    return this.pagina.getByRole('button', { name: nombre, exact: true }).first();
  }

  /** Pantallas de configuración que el menú agrupa bajo el desplegable "Organización". */
  static readonly entradasDeOrganizacion = ['Departamentos', 'Feriados', 'Catálogos', 'Empleados'];

  /** Pantallas que el menú agrupa bajo el desplegable "Registros". */
  static readonly entradasDeRegistros = ['Ausencias y tardanzas', 'Horas extra'];

  /** Pantallas que el menú agrupa bajo el desplegable "Planilla". */
  static readonly entradasDePlanilla = ['Planilla quincenal', 'Mis recibos'];

  /** Pantallas que el menú agrupa bajo el desplegable "Reportes". */
  static readonly entradasDeReportes = ['Panel de Gerencia', 'Auditoría'];

  /** Abre el desplegable "Reportes", exige las entradas `presentes` y que no estén las `ausentes`, y lo cierra. */
  async esperarEntradasDeReportes(presentes: string[], ausentes: string[]) {
    await this.menu('Reportes').click();
    for (const entrada of presentes) await expect(this.pagina.getByRole('menuitem', { name: entrada, exact: true })).toBeVisible();
    for (const entrada of ausentes) await expect(this.pagina.getByRole('menuitem', { name: entrada, exact: true })).toHaveCount(0);
    await this.pagina.keyboard.press('Escape');
    await expect(this.pagina.getByRole('menuitem', { name: presentes[0], exact: true })).toHaveCount(0);
  }

  /** Abre una pantalla por el menú real; Departamentos, Feriados y Catálogos se eligen dentro de "Organización", Ausencias y tardanzas y Horas extra dentro de "Registros", y Planilla quincenal y Mis recibos dentro de "Planilla". */
  async irA(nombre: string) {
    const grupo = PantallaInicio.entradasDeOrganizacion.includes(nombre)
      ? 'Organización'
      : PantallaInicio.entradasDeRegistros.includes(nombre)
        ? 'Registros'
        : PantallaInicio.entradasDePlanilla.includes(nombre)
          ? 'Planilla'
          : PantallaInicio.entradasDeReportes.includes(nombre)
            ? 'Reportes'
            : null;
    if (grupo) {
      await this.menu(grupo).click();
      await this.pagina.getByRole('menuitem', { name: nombre, exact: true }).click();
      return;
    }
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

  /** La tabla está paginada (20 por página, por apellido): se pasa de página con "Siguiente" hasta que aparezca la fila. */
  async desplazarHastaFila(correo: string) {
    const siguiente = this.pagina.getByRole('button', { name: 'Siguiente', exact: true });
    const indicador = this.pagina.getByText(/^Página [0-9]+ de [0-9]+$/).or(this.pagina.getByLabel(/^Página [0-9]+ de [0-9]+$/)).first();
    const leerIndicador = () => indicador.evaluate((e) => e.getAttribute('aria-label') ?? e.textContent);
    for (let intento = 0; intento < 20 && (await this.fila(correo).count()) === 0 && (await siguiente.isEnabled()); intento++) {
      const anterior = await leerIndicador();
      await siguiente.click();
      // Se espera a que el indicador cambie ("Página 1 de 3" a "Página 2 de 3"): la nueva página ya se pintó.
      await expect.poll(leerIndicador).not.toBe(anterior);
    }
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

  /**
   * Con la ventana ya ajustada al ancho que se quiere probar: el botón "Contraseña temporal" de la fila se ve entero dentro de la
   * ventana (su caja, publicada por el árbol de accesibilidad, no pasa del borde derecho) y la página no tiene desbordamiento horizontal.
   */
  async esperarContrasenaTemporalSinDesbordar(correo: string) {
    const boton = this.fila(correo).getByRole('button', { name: 'Contraseña temporal' });
    await expect(boton).toBeVisible();
    const caja = await boton.boundingBox();
    const ancho = this.pagina.viewportSize()!.width;
    expect(caja, 'caja del botón Contraseña temporal').not.toBeNull();
    expect(caja!.x + caja!.width, 'borde derecho del botón dentro de la ventana').toBeLessThanOrEqual(ancho);
    const desborde = await this.pagina.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);
    expect(desborde, 'desbordamiento horizontal de la página').toBeLessThanOrEqual(0);
  }

  /** Vista de RRHH: gestiona a la persona dada, no a sí misma, y el admin no aparece. */
  async esperarVistaDeRrhh(correoGestionable: string, correoPropio: string, correoAdmin: string) {
    await this.esperarVisible();
    for (const accion of ['Editar', 'Desactivar', 'Contraseña temporal']) {
      await expect(this.fila(correoGestionable).getByRole('button', { name: accion, exact: true })).toBeVisible();
    }
    await expect(this.fila(correoPropio)).toBeVisible();
    await expect(this.fila(correoPropio).getByRole('button')).toHaveCount(0);
    await expect(this.fila(correoAdmin)).toHaveCount(0);
  }

  /** Abre "Nuevo usuario", revisa qué roles ofrece el desplegable y cierra sin crear nada. */
  async esperarRolesDelFormulario(ofrecidos: string[], ausentes: string[]) {
    await this.pagina.getByRole('button', { name: 'Nuevo usuario' }).click();
    await this.pagina.getByRole('button', { name: /Rol/ }).click();
    for (const rol of ofrecidos) await expect(this.pagina.getByRole('menuitem', { name: rol, exact: true })).toBeVisible();
    for (const rol of ausentes) await expect(this.pagina.getByRole('menuitem', { name: rol, exact: true })).toHaveCount(0);
    await this.pagina.keyboard.press('Escape');
    await expect(this.pagina.getByRole('menuitem')).toHaveCount(0);
    await this.cancelarDialogo();
  }

  /** Abre "Editar" en la fila, comprueba que el rol no se puede cambiar y cierra sin guardar. */
  async esperarRolNoEditable(correo: string) {
    await this.fila(correo).getByRole('button', { name: 'Editar', exact: true }).click();
    const dialogo = this.pagina.getByRole('alertdialog');
    await expect(dialogo.getByLabel('Apellido', { exact: true })).toBeVisible();
    await expect(dialogo.getByRole('button', { name: /Rol/ })).toHaveCount(0);
    await this.cancelarDialogo();
  }

  private async cancelarDialogo() {
    const dialogo = this.pagina.getByRole('alertdialog');
    await dialogo.getByRole('button', { name: 'Cancelar' }).click();
    await expect(dialogo).toHaveCount(0);
  }

  async editarApellido(correo: string, apellido: string) {
    await this.fila(correo).getByRole('button', { name: 'Editar', exact: true }).click();
    const dialogo = this.pagina.getByRole('alertdialog');
    await escribirEnCampo(this.pagina, 'Apellido', apellido, dialogo);
    await dialogo.getByRole('button', { name: 'Guardar' }).click();
    await expect(dialogo).toHaveCount(0);
  }

  async activar(correo: string) {
    await this.fila(correo).getByRole('button', { name: 'Activar', exact: true }).click();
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
export async function elegirEnDesplegable(pagina: Page, dentroDe: Locator, etiqueta: string, opcion: string, exacta = true) {
  await dentroDe.getByRole('button', { name: new RegExp(etiqueta) }).click();
  // Las listas largas (horas) solo construyen las opciones visibles: se rueda el menú hasta que aparezca la pedida.
  const elemento = pagina.getByRole('menuitem', { name: opcion, exact: exacta });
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
  private readonly selector: SelectorDeFecha;

  constructor(private readonly pagina: Page) {
    this.selector = new SelectorDeFecha(pagina);
  }

  private get dialogo() {
    return this.pagina.getByRole('alertdialog');
  }

  async esperarVisible() {
    await expect(this.pagina.getByRole('button', { name: 'Agregar feriado' })).toBeVisible();
  }

  /** Filas de la tabla con ese nombre (un feriado de varios días tiene una fila por día). */
  fila(nombre: string) {
    return this.pagina.getByRole('row').filter({ hasText: nombre });
  }

  /** Abre "Agregar feriado" y llena nombre, Desde, Hasta (opcional) y la casilla "Se repite cada año"; no guarda. */
  async llenarFormulario(nombre: string, datos: { desde: Date; hasta?: Date; recurrente?: boolean }) {
    await this.pagina.getByRole('button', { name: 'Agregar feriado' }).click();
    await escribirEnCampo(this.pagina, 'Nombre', nombre, this.dialogo);
    await this.dialogo.getByLabel('Desde', { exact: true }).click();
    await this.selector.elegirDia(datos.desde);
    if (datos.hasta) {
      await this.dialogo.getByLabel('Hasta (opcional)', { exact: true }).click();
      await this.selector.elegirDia(datos.hasta);
    }
    if (datos.recurrente) await this.dialogo.getByRole('checkbox', { name: 'Se repite cada año' }).click();
  }

  async guardar() {
    await this.dialogo.getByRole('button', { name: 'Guardar' }).click();
  }

  /** Agrega un feriado (de un día, de varios con `hasta`, o que se repite cada año) y espera que el diálogo se cierre. */
  async agregar(nombre: string, datos: { desde: Date; hasta?: Date; recurrente?: boolean }) {
    await this.llenarFormulario(nombre, datos);
    await this.guardar();
    await expect(this.dialogo).toHaveCount(0);
  }

  async esperarMensajeEnDialogo(mensaje: string | RegExp) {
    await expect(this.dialogo.getByText(mensaje).or(this.dialogo.getByLabel(mensaje)).first()).toBeVisible();
  }

  async cancelarDialogo() {
    await this.dialogo.getByRole('button', { name: 'Cancelar' }).click();
    await expect(this.dialogo).toHaveCount(0);
  }

  /** El desplegable de año ("Año 2026") ofrece el actual y sus vecinos. */
  async cambiarAnio(desde: number, hasta: number) {
    await elegirEnDesplegable(this.pagina, this.pagina.locator('body'), `Año ${desde}`, `Año ${hasta}`);
  }

  async esperarEnFila(nombre: string, contenido: string | RegExp) {
    await expect(this.fila(nombre)).toContainText(contenido);
  }

  /**
   * Fila por su nombre accesible (la fecha y todas las celdas). Las filas de feriados que se repiten cada año llevan una etiqueta
   * "Cada año" que Flutter publica como casilla: la celda del nombre deja de tener texto propio y `fila` (por texto) no la encuentra.
   */
  filaAccesible(nombre: string, ...fragmentos: string[]) {
    const todos = [nombre, ...fragmentos].map((texto) => `(?=.*${escaparParaRegExp(texto)})`).join('');
    return this.pagina.getByRole('row', { name: new RegExp(`^${todos}`) });
  }

  async esperarFilaAccesible(nombre: string, ...fragmentos: string[]) {
    await expect(this.filaAccesible(nombre, ...fragmentos)).toBeVisible();
  }

  /** La fila lleva la etiqueta "Cada año" (publicada como casilla). */
  async esperarCadaAnio(nombre: string) {
    await expect(this.filaAccesible(nombre).getByRole('checkbox', { name: 'Cada año' })).toBeVisible();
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

  /** Abre la pestaña "Parámetros de planilla", cambia el nombre de la empresa y guarda; espera el aviso de la pantalla. */
  async guardarNombreDeLaEmpresa(nombre: string) {
    await this.pagina.getByRole('tab', { name: 'Parámetros de planilla' }).click();
    await escribirEnCampo(this.pagina, 'Nombre de la empresa', nombre);
    await this.pagina.getByRole('button', { name: 'Guardar parámetros' }).click();
    await expect(texto(this.pagina, 'Parámetros guardados.')).toBeVisible();
  }
}

/** El selector de fecha de Flutter (en inglés): se avanza de mes hasta ver el mes pedido y se pulsa o inspecciona el día. */
class SelectorDeFecha {
  constructor(private readonly pagina: Page) {}

  private static readonly meses = ['January', 'February', 'March', 'April', 'May', 'June', 'July', 'August', 'September', 'October', 'November', 'December'];

  private botonDelDia(fecha: Date) {
    const mes = SelectorDeFecha.meses[fecha.getMonth()];
    return this.pagina.getByRole('button', { name: new RegExp(`^${fecha.getDate()}, .*${mes}.*${fecha.getFullYear()}`) });
  }

  /** true si el mes visible es posterior al de `fecha` (hay que retroceder), false si es anterior; null si no se pudo leer. */
  private async mesVisibleEsPosteriorA(fecha: Date): Promise<boolean | null> {
    const nombre = await this.pagina.getByRole('button', { name: /^\d+, \w+, \w+ \d+, \d{4}/ }).first().evaluate((e) => e.getAttribute('aria-label') ?? e.textContent, undefined, { timeout: 1500 }).catch(() => null);
    const partes = nombre?.match(/, (\w+) \d+, (\d{4})/);
    if (!partes) return null;
    const mesVisible = SelectorDeFecha.meses.indexOf(partes[1]);
    if (mesVisible < 0) return null;
    return Number(partes[2]) * 12 + mesVisible > fecha.getFullYear() * 12 + fecha.getMonth();
  }

  /** Avanza ("Mes siguiente") o retrocede ("Mes anterior", si la fecha es pasada) hasta que algún día de ese mes sea visible. */
  private async irAlMes(fecha: Date) {
    const mes = SelectorDeFecha.meses[fecha.getMonth()];
    const algunDiaDelMes = this.pagina.getByRole('button', { name: new RegExp(`^\\d+, .*${mes}.*${fecha.getFullYear()}`) }).first();
    for (let intento = 0; intento < 14; intento++) {
      // Se espera un momento a que el calendario termine de pintar el mes antes de decidir si hay que avanzar.
      const yaEstaEnElMes = await algunDiaDelMes.waitFor({ timeout: 1500 }).then(() => true, () => false);
      if (yaEstaEnElMes) return;
      // El sentido sale del mes que muestra el calendario (un selector puede abrir en un mes distinto del de hoy).
      const esPasada = await this.mesVisibleEsPosteriorA(fecha) ?? fecha.getTime() < Date.now();
      await this.pagina.getByRole('button', { name: esPasada ? /Mes anterior|Previous month/ : /Mes siguiente|Next month/ }).click();
    }
    throw new Error(`El calendario no llegó al mes de ${fecha.toDateString()}.`);
  }

  async elegirDia(fecha: Date) {
    await this.irAlMes(fecha);
    await this.botonDelDia(fecha).click();
    await this.pagina.getByRole('button', { name: /^(Aceptar|OK)$/ }).click();
  }

  /**
   * Prueba positiva de que `fecha` está bloqueado: en el mismo calendario abierto, un día vecino que sí se puede
   * elegir aparece como botón habilitado (así se demuestra que la etiqueta y el mes son correctos), y `fecha`
   * no aparece como botón o aparece deshabilitada.
   */
  async esperarDiaBloqueado(fecha: Date, vecinoElegible: Date) {
    await this.irAlMes(fecha);
    await expect(this.botonDelDia(vecinoElegible)).toBeEnabled();
    const boton = this.botonDelDia(fecha);
    if ((await boton.count()) > 0) await expect(boton).toBeDisabled();
  }
}

export class PantallaMisSolicitudes {
  private readonly selector: SelectorDeFecha;

  constructor(private readonly pagina: Page) {
    this.selector = new SelectorDeFecha(pagina);
  }

  private get dialogo() {
    return this.pagina.getByRole('alertdialog');
  }

  async abrirDesdeMenu() {
    await new PantallaInicio(this.pagina).irA('Mis solicitudes');
    await this.esperarVisible();
  }

  async esperarVisible() {
    await expect(this.pagina.getByRole('button', { name: 'Nueva solicitud' })).toBeVisible();
  }

  /** Fila de la tabla con ese tipo y esas fechas (por ejemplo "Vacaciones" y "28/12/2026"). */
  fila(tipo: string, fechas: string) {
    return this.pagina.getByRole('row').filter({ hasText: tipo }).filter({ hasText: fechas });
  }

  async esperarEstado(tipo: string, fechas: string, estado: string | RegExp) {
    await expect(this.fila(tipo, fechas)).toContainText(estado);
  }

  private async elegirFecha(campo: 'Fecha de inicio' | 'Fecha de fin', fecha: Date) {
    await this.dialogo.getByLabel(campo, { exact: true }).click();
    await this.selector.elegirDia(fecha);
  }

  private async enviar() {
    await this.dialogo.getByRole('button', { name: 'Enviar' }).click();
    await expect(this.dialogo).toHaveCount(0);
  }

  async pedirVacacionesDeUnDia(fecha: Date) {
    await this.pagina.getByRole('button', { name: 'Nueva solicitud' }).click();
    await this.elegirFecha('Fecha de inicio', fecha);
    await this.elegirFecha('Fecha de fin', fecha);
    await this.enviar();
  }

  /** Abre el formulario, elige las fechas de vacaciones y deja el formulario abierto (sin enviar). */
  async prepararVacaciones(inicio: Date, fin: Date) {
    await this.pagina.getByRole('button', { name: 'Nueva solicitud' }).click();
    await this.elegirFecha('Fecha de inicio', inicio);
    await this.elegirFecha('Fecha de fin', fin);
  }

  /** La advertencia de saldo del formulario abierto (resaltada; no bloquea el envío). */
  async esperarAdvertenciaEnElFormulario(advertencia: string) {
    await expect(this.dialogo.getByText(advertencia).or(this.dialogo.getByLabel(advertencia)).first()).toBeVisible();
  }

  async enviarFormulario() {
    await this.enviar();
  }

  async pedirPermisoDeDia(tipoDePermiso: string, fecha: Date) {
    await this.pagina.getByRole('button', { name: 'Nueva solicitud' }).click();
    await elegirEnDesplegable(this.pagina, this.dialogo, 'Tipo de solicitud', 'Permiso de día');
    await elegirEnDesplegable(this.pagina, this.dialogo, 'Tipo de permiso', tipoDePermiso);
    await this.elegirFecha('Fecha de inicio', fecha);
    await this.elegirFecha('Fecha de fin', fecha);
    await this.enviar();
  }

  /** Permiso por horas de uno o varios días (`fin` opcional): la misma franja `desde`–`hasta` cada día laborable del rango. */
  async pedirPermisoPorHoras(tipoDePermiso: string, inicio: Date, fin: Date | null, desde: string, hasta: string) {
    await this.pagina.getByRole('button', { name: 'Nueva solicitud' }).click();
    await elegirEnDesplegable(this.pagina, this.dialogo, 'Tipo de solicitud', 'Permiso por horas');
    await elegirEnDesplegable(this.pagina, this.dialogo, 'Tipo de permiso', tipoDePermiso);
    await this.elegirFecha('Fecha de inicio', inicio);
    if (fin) await this.elegirFecha('Fecha de fin', fin);
    await elegirEnDesplegable(this.pagina, this.dialogo, 'Desde', desde);
    await elegirEnDesplegable(this.pagina, this.dialogo, 'Hasta', hasta);
    await this.enviar();
  }

  /** Abre el formulario "Ajustar y reenviar" de una devuelta. */
  async abrirAjuste(tipo: string, fechas: string) {
    await this.fila(tipo, fechas).getByRole('button', { name: 'Ajustar y reenviar' }).click();
    await expect(this.dialogo).toBeVisible();
  }

  /** Abre el calendario de inicio y comprueba que `fecha` no se puede elegir mientras `vecinoElegible` sí. */
  async esperarDiaBloqueadoEnElCalendario(fecha: Date, vecinoElegible: Date) {
    await this.dialogo.getByLabel('Fecha de inicio', { exact: true }).click();
    await this.selector.esperarDiaBloqueado(fecha, vecinoElegible);
  }

  /** Con el calendario de inicio abierto elige el nuevo día, elige el mismo como fin y reenvía. */
  async elegirNuevoDiaYReenviar(fecha: Date) {
    await this.selector.elegirDia(fecha);
    await this.elegirFecha('Fecha de fin', fecha);
    await this.enviar();
  }

  async cancelar(tipo: string, fechas: string) {
    await this.fila(tipo, fechas).getByRole('button', { name: 'Cancelar', exact: true }).click();
    await this.dialogo.getByRole('button', { name: 'Sí, cancelar' }).click();
    await expect(this.dialogo).toHaveCount(0);
  }
}

export class PantallaAprobaciones {
  constructor(private readonly pagina: Page) {}

  private get dialogo() {
    return this.pagina.getByRole('alertdialog');
  }

  async abrirDesdeMenu() {
    await new PantallaInicio(this.pagina).irA('Aprobaciones');
    await expect(texto(this.pagina, /Bandeja del supervisor|Aprobación final de RRHH/)).toBeVisible();
  }

  /** Fila de la bandeja de esa persona (con su tipo de solicitud). */
  fila(persona: string, tipo: string) {
    return this.pagina.getByRole('row').filter({ hasText: persona }).filter({ hasText: tipo });
  }

  async esperarEnBandeja(persona: string, tipo: string) {
    await expect(this.fila(persona, tipo)).toBeVisible();
  }

  async esperarFueraDeLaBandeja(persona: string, tipo: string) {
    await expect(this.fila(persona, tipo)).toHaveCount(0);
  }

  /** La columna "Saldo" de la fila muestra el texto (la advertencia solo aparece en vacaciones). */
  async esperarSaldoEnFila(persona: string, tipo: string, saldo: string) {
    await expect(this.fila(persona, tipo)).toContainText(saldo);
  }

  /** Filas de datos de la bandeja, en el orden en que se muestran (sin el encabezado). */
  filasDeDatos() {
    return this.pagina.getByRole('row').filter({ hasNotText: 'Persona' });
  }

  /** Abre el diálogo de aprobar; en permisos, `sinGoce` apaga el interruptor de goce de sueldo. */
  async aprobar(persona: string, tipo: string, opciones: { sinGoce?: boolean; advertenciaDeSaldo?: string } = {}) {
    await this.fila(persona, tipo).getByRole('button', { name: 'Aprobar', exact: true }).click();
    await expect(this.dialogo).toBeVisible();
    if (opciones.advertenciaDeSaldo) {
      await expect(this.dialogo.getByText(opciones.advertenciaDeSaldo).or(this.dialogo.getByLabel(opciones.advertenciaDeSaldo)).first()).toBeVisible();
    }
    if (opciones.sinGoce) await this.dialogo.getByRole('switch', { name: 'Con goce de sueldo' }).click();
    await this.dialogo.getByRole('button', { name: 'Aprobar', exact: true }).click();
    await expect(this.dialogo).toHaveCount(0);
  }
}

/** Las pestañas de Aprobaciones con su contador ("Horas extra (1)"), y las bandejas de horas extra y de ausencias y tardanzas. */
export class PestanasDeAprobaciones {
  constructor(private readonly pagina: Page) {}

  private pestana(nombre: string) {
    return this.pagina.getByRole('tab', { name: new RegExp(`^${nombre}`) });
  }

  async esperarPestanas(nombres: string[]) {
    await expect(this.pagina.getByRole('tab')).toHaveCount(nombres.length);
    for (const nombre of nombres) await expect(this.pestana(nombre)).toBeVisible();
  }

  /** La pestaña muestra su contador: "Horas extra (2)". */
  async esperarContador(nombre: string, cantidad: number) {
    await expect(this.pagina.getByRole('tab', { name: new RegExp(`^${nombre} \\(${cantidad}\\)`) })).toBeVisible();
  }

  async abrir(nombre: string) {
    await this.pestana(nombre).click();
  }

  /** Fila de la bandeja de esa persona (con un fragmento del horario o de la fecha para distinguir sus registros). */
  fila(persona: string, detalle: string | RegExp = '') {
    return this.pagina.getByRole('row').filter({ hasText: persona }).filter({ hasText: detalle });
  }

  async esperarFila(persona: string, detalle: string | RegExp = '') {
    await expect(this.fila(persona, detalle)).toBeVisible();
  }

  async esperarSinFila(persona: string, detalle: string | RegExp = '') {
    await expect(this.fila(persona, detalle)).toHaveCount(0);
  }

  /** Abre el diálogo de la acción de la fila, la confirma con el botón del diálogo y espera que se cierre. */
  async decidir(persona: string, detalle: string | RegExp, accion: string, confirmar = accion) {
    await this.fila(persona, detalle).getByRole('button', { name: accion, exact: true }).click();
    const dialogo = this.pagina.getByRole('alertdialog');
    await expect(dialogo).toBeVisible();
    await dialogo.getByRole('button', { name: confirmar, exact: true }).click();
    await expect(dialogo).toHaveCount(0);
  }

  /** Rechaza horas extra: abre el diálogo, escribe el motivo y confirma. */
  async rechazar(persona: string, detalle: string | RegExp, motivo: string) {
    await this.fila(persona, detalle).getByRole('button', { name: 'Rechazar', exact: true }).click();
    const dialogo = this.pagina.getByRole('alertdialog');
    await expect(dialogo).toBeVisible();
    await escribirEnCampo(this.pagina, 'Motivo', motivo, dialogo);
    await dialogo.getByRole('button', { name: 'Rechazar', exact: true }).click();
    await expect(dialogo).toHaveCount(0);
  }
}

/** El diálogo "Desglose de horas extra": tabla de tramos con su fila de total. */
export class DialogoDesgloseDeHorasExtra {
  constructor(private readonly pagina: Page) {}

  /** Abre el diálogo con el botón "Ver desglose" de la fila indicada. */
  static async abrirDesde(pagina: Page, fila: Locator): Promise<DialogoDesgloseDeHorasExtra> {
    await fila.getByRole('button', { name: 'Ver desglose' }).click();
    // El título del diálogo no llega al árbol de accesibilidad (solo la tabla y "Cerrar"): se espera al diálogo mismo.
    await expect(pagina.getByRole('dialog')).toBeVisible();
    return new DialogoDesgloseDeHorasExtra(pagina);
  }

  /** Alguna fila del desglose contiene todos esos textos (por ejemplo "Nocturno", "1.50"). */
  async esperarFila(...fragmentos: (string | RegExp)[]) {
    let fila = this.pagina.getByRole('row');
    for (const fragmento of fragmentos) fila = fila.filter({ hasText: fragmento });
    await expect(fila.first()).toBeVisible();
  }

  async esperarTexto(contenido: string | RegExp) {
    await expect(texto(this.pagina, contenido)).toBeVisible();
  }

  async cerrar() {
    await this.pagina.getByRole('button', { name: 'Cerrar' }).click();
    await expect(this.pagina.getByRole('dialog')).toHaveCount(0);
  }
}

/** Pantalla "Ausencias y tardanzas" (menú Registros): formulario de registro e historial. */
export class PantallaIncidencias {
  private readonly selector: SelectorDeFecha;

  constructor(private readonly pagina: Page) {
    this.selector = new SelectorDeFecha(pagina);
  }

  async abrirDesdeMenu() {
    await new PantallaInicio(this.pagina).irA('Ausencias y tardanzas');
    await expect(texto(this.pagina, 'Nuevo registro')).toBeVisible();
    await expect(texto(this.pagina, 'Mis registros')).toBeVisible();
  }

  async elegirTipo(tipo: 'Ausencia' | 'Tardanza') {
    await this.pagina.getByRole('button', { name: tipo, exact: true }).or(this.pagina.getByRole('radio', { name: tipo, exact: true })).first().click();
  }

  private async elegirFecha(campo: string, fecha: Date) {
    await this.pagina.getByLabel(campo, { exact: true }).click();
    await this.selector.elegirDia(fecha);
  }

  /** RRHH: registra para otro empleado (lo busca por cédula). */
  async registrarPara(cedula: string, nombreCompleto: string) {
    await elegirEnDesplegable(this.pagina, this.pagina.locator('body'), 'Registrar para', 'Otro empleado');
    await escribirEnCampo(this.pagina, 'Buscar empleado', cedula);
    await this.pagina.getByText(nombreCompleto).or(this.pagina.getByLabel(new RegExp(nombreCompleto))).first().click();
    await expect(texto(this.pagina, `Registrando para ${nombreCompleto}`)).toBeVisible();
  }

  async elegirDecision(decision: 'Justificada' | 'Injustificada') {
    await elegirEnDesplegable(this.pagina, this.pagina.locator('body'), 'Decisión', decision);
  }

  /** Llena una ausencia de un solo día con un motivo escrito en "Otro". */
  async llenarAusencia(dia: Date, motivoOtro: string) {
    await this.elegirTipo('Ausencia');
    await this.elegirFecha('Fecha de inicio', dia);
    await this.elegirMotivoOtro(motivoOtro);
  }

  async llenarTardanza(dia: Date, horaDeLlegada: string, motivoOtro: string) {
    await this.elegirTipo('Tardanza');
    await this.elegirFecha('Fecha', dia);
    await escribirEnCampo(this.pagina, 'Hora de llegada (HH:MM)', horaDeLlegada);
    await this.elegirMotivoOtro(motivoOtro);
  }

  private async elegirMotivoOtro(motivoOtro: string) {
    await elegirEnDesplegable(this.pagina, this.pagina.locator('body'), 'Motivo', 'Otro');
    await escribirEnCampo(this.pagina, 'Describe el motivo', motivoOtro);
  }

  async registrar() {
    await this.pagina.getByRole('button', { name: 'Registrar', exact: true }).click();
  }

  async esperarMensaje(mensaje: string | RegExp) {
    await expect(texto(this.pagina, mensaje)).toBeVisible();
  }

  /** Fila del historial con ese tipo y esas fechas ("Ausencia", "27/11/2026"). */
  fila(tipo: string, fechas: string) {
    return this.pagina.getByRole('row').filter({ hasText: tipo }).filter({ hasText: fechas });
  }

  async esperarEstado(tipo: string, fechas: string, estado: string | RegExp) {
    await expect(this.fila(tipo, fechas)).toContainText(estado);
  }
}

/** Pantalla "Horas extra" (menú Registros): formulario de registro e historial con el desglose. */
export class PantallaHorasExtra {
  private readonly selector: SelectorDeFecha;

  constructor(private readonly pagina: Page) {
    this.selector = new SelectorDeFecha(pagina);
  }

  async abrirDesdeMenu() {
    await new PantallaInicio(this.pagina).irA('Horas extra');
    await expect(texto(this.pagina, 'Nuevo registro')).toBeVisible();
    await expect(texto(this.pagina, 'Mis registros')).toBeVisible();
  }

  async llenar(dia: Date, inicio: string, fin: string, comentario?: string) {
    await this.pagina.getByLabel('Fecha', { exact: true }).click();
    await this.selector.elegirDia(dia);
    await elegirEnDesplegable(this.pagina, this.pagina.locator('body'), 'Hora de inicio', inicio);
    await elegirEnDesplegable(this.pagina, this.pagina.locator('body'), 'Hora de fin', fin);
    if (comentario) await escribirEnCampo(this.pagina, 'Comentario (opcional)', comentario);
  }

  async esperarTotal(total: string) {
    await expect(texto(this.pagina, `Total: ${total}`)).toBeVisible();
  }

  async registrar() {
    await this.pagina.getByRole('button', { name: 'Registrar', exact: true }).click();
  }

  async esperarMensaje(mensaje: string | RegExp) {
    await expect(texto(this.pagina, mensaje)).toBeVisible();
  }

  /** Fila del historial con esa fecha ("27/11/2026"). */
  fila(fecha: string) {
    return this.pagina.getByRole('row').filter({ hasText: fecha });
  }

  async esperarEstado(fecha: string, estado: string | RegExp) {
    await expect(this.fila(fecha)).toContainText(estado);
  }
}

/** Pantalla "Empleados" de RRHH (menú Organización): saldo de cada persona, datos laborales y ajustes manuales. */
export class PantallaEmpleados {
  private readonly selector: SelectorDeFecha;

  constructor(private readonly pagina: Page) {
    this.selector = new SelectorDeFecha(pagina);
  }

  private get dialogo() {
    return this.pagina.getByRole('alertdialog');
  }

  async abrirDesdeMenu() {
    await new PantallaInicio(this.pagina).irA('Empleados');
    await expect(this.pagina.getByRole('button', { name: 'Ajustar saldo' }).first()).toBeVisible();
  }

  /** El campo Buscar se aplica con Enter. */
  async buscar(texto: string) {
    await escribirEnCampo(this.pagina, 'Buscar', texto);
    await this.pagina.keyboard.press('Enter');
  }

  /** Fila de la tabla de la persona con esa cédula. */
  fila(cedula: string) {
    return this.pagina.getByRole('row').filter({ hasText: cedula });
  }

  async esperarEnFila(cedula: string, contenido: string | RegExp) {
    await expect(this.fila(cedula)).toContainText(contenido);
  }

  async registrarFechaDeIngreso(cedula: string, fecha: Date) {
    await this.fila(cedula).getByRole('button', { name: 'Datos laborales' }).click();
    await expect(this.dialogo).toBeVisible();
    await this.dialogo.getByLabel('Fecha de ingreso', { exact: true }).click();
    await this.selector.elegirDia(fecha);
    await this.dialogo.getByRole('button', { name: 'Guardar' }).click();
    await expect(this.dialogo).toHaveCount(0);
  }

  async ajustarSaldo(cedula: string, dias: string, motivo: string, resultadoEsperado: string) {
    await this.fila(cedula).getByRole('button', { name: 'Ajustar saldo' }).click();
    await expect(this.dialogo).toBeVisible();
    await escribirEnCampo(this.pagina, 'Días (+ suma, − resta)', dias, this.dialogo);
    await expect(texto(this.pagina, resultadoEsperado)).toBeVisible();
    await escribirEnCampo(this.pagina, 'Motivo', motivo, this.dialogo);
    await this.dialogo.getByRole('button', { name: 'Guardar' }).click();
    await expect(this.dialogo).toHaveCount(0);
  }
}

/** Escapa un texto para usarlo dentro de una expresión regular. */
function escaparParaRegExp(contenido: string): string {
  return contenido.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
}

/**
 * Lo que comparten la pantalla Calendario y la tarjeta de Mi portal: la cuadrícula del mes y el diálogo de un día.
 * Cada día es un botón con etiqueta "2 de marzo, 1 persona fuera" (en la semana agrega ": Ana Ruiz, Permiso 09:00 – 11:00").
 */
abstract class CuadriculaDelCalendario {
  /** Mes que se está viendo (se recuerda para saber cuántas veces pulsar Siguiente o Anterior). */
  protected mesVisible = new Date();

  constructor(protected readonly pagina: Page) {}

  protected abstract avanzar(): Promise<void>;
  protected abstract retroceder(): Promise<void>;
  /** Espera el título que muestra la pantalla para ese mes (así se sabe que terminó de cambiar). */
  protected abstract esperarTituloDelMes(fecha: Date): Promise<void>;
  /** Cómo muestra esta pantalla el detalle de un día (a 1280 px, el ancho de QA): al lado como panel o en un diálogo. */
  protected abstract readonly modoDetalle: ModoDelDetalle;

  /** Pulsa Siguiente o Anterior (los botones, no la URL) hasta llegar al mes de `fecha`. */
  async irAlMes(fecha: Date) {
    const pasos = mesesEntre(this.mesVisible, fecha);
    for (let i = 0; i < Math.abs(pasos); i++) await (pasos > 0 ? this.avanzar() : this.retroceder());
    this.mesVisible = new Date(fecha.getFullYear(), fecha.getMonth(), 1);
    await this.esperarTituloDelMes(fecha);
  }

  /** Botón del día; `resto` es lo que sigue a "2 de marzo, " en su etiqueta (la etiqueta empieza por ese texto). */
  boton(fecha: Date, resto: string | RegExp) {
    const fragmento = typeof resto === 'string' ? escaparParaRegExp(resto) : resto.source;
    return this.pagina.getByRole('button', { name: new RegExp(`^${fecha.getDate()} de ${nombreDelMes(fecha)}, ${fragmento}`) });
  }

  /** Va al mes del día y espera su etiqueta (por ejemplo "2 personas fuera" o "nadie fuera"). */
  async esperarDia(fecha: Date, resto: string | RegExp) {
    await this.irAlMes(fecha);
    await expect(this.boton(fecha, resto)).toBeVisible();
  }

  /** Abre el detalle del día (panel o diálogo) y espera a que muestre su título ("2 de marzo de 2027"). */
  async abrirDia(fecha: Date): Promise<DetalleDelDia> {
    await this.irAlMes(fecha);
    await this.boton(fecha, '').click();
    const detalle = new DetalleDelDia(this.pagina, this.modoDetalle);
    await detalle.esperarModo();
    await detalle.esperarTitulo(fecha);
    return detalle;
  }
}

/** Cómo se muestra el detalle de un día: panel fijo a la derecha o diálogo. */
type ModoDelDetalle = 'panel' | 'dialogo';

/**
 * La lista completa de quién está fuera un día. Según el ancho disponible la web la muestra como panel fijo a la
 * derecha (grupo "Detalle del día", sin botón Cerrar) o como diálogo (con Cerrar). Cada pantalla declara el modo
 * que espera (a 1280 px: panel en la pantalla Calendario, diálogo en la tarjeta de Mi portal) y aquí se comprueba.
 */
export class DetalleDelDia {
  constructor(
    private readonly pagina: Page,
    private readonly modo: ModoDelDetalle,
  ) {}

  private get dialogo() {
    return this.pagina.getByRole('alertdialog');
  }

  private get panel() {
    return this.pagina.getByRole('group', { name: 'Detalle del día' });
  }

  /** El contenedor del modo esperado. */
  private get raiz() {
    return this.modo === 'panel' ? this.panel : this.dialogo;
  }

  /** Comprueba que el detalle apareció en el modo esperado (y no en el otro). */
  async esperarModo() {
    await expect(this.raiz).toBeVisible();
    if (this.modo === 'panel') await expect(this.dialogo).toHaveCount(0);
  }

  async esperarTitulo(fecha: Date) {
    await this.esperarTexto(`${fecha.getDate()} de ${nombreDelMes(fecha)} de ${fecha.getFullYear()}`);
  }

  async esperarTexto(contenido: string | RegExp) {
    await expect(this.raiz.getByText(contenido).or(this.raiz.getByLabel(contenido)).first()).toBeVisible();
  }

  async esperarSinTexto(contenido: string | RegExp) {
    await expect(this.raiz.getByText(contenido).or(this.raiz.getByLabel(contenido))).toHaveCount(0);
  }

  /** Cierra el diálogo. El panel no tiene Cerrar: su modo ya se comprobó al abrirlo. */
  async cerrar() {
    if (this.modo === 'panel') return;
    await this.dialogo.getByRole('button', { name: 'Cerrar' }).click();
    await expect(this.dialogo).toHaveCount(0);
  }
}

/** Pantalla Calendario (menú "Calendario"): mes y semana, y para RRHH y Gerencia el filtro de departamento. */
export class PantallaCalendario extends CuadriculaDelCalendario {
  protected readonly modoDetalle = 'panel';

  protected async avanzar() {
    await this.pagina.getByRole('button', { name: 'Siguiente', exact: true }).click();
  }

  protected async retroceder() {
    await this.pagina.getByRole('button', { name: 'Anterior', exact: true }).click();
  }

  protected async esperarTituloDelMes(fecha: Date) {
    // El título del mes forma parte de la etiqueta del grupo de la cabecera (termina en "Noviembre 2026").
    await expect(texto(this.pagina, new RegExp(tituloDelMes(fecha)))).toBeVisible();
  }

  async abrirDesdeMenu() {
    await new PantallaInicio(this.pagina).irA('Calendario');
    await expect(texto(this.pagina, 'Quién está fuera y cuándo')).toBeVisible();
    // Al abrir, la pantalla muestra el mes de hoy.
    this.mesVisible = new Date();
    await this.esperarTituloDelMes(this.mesVisible);
  }

  /** Pasa a la vista Semana: se abre la semana del último día que se tocó. */
  async verSemana() {
    await this.pagina.getByRole('button', { name: 'Semana', exact: true }).or(this.pagina.getByRole('radio', { name: 'Semana', exact: true })).first().click();
    // Título de la semana (al final de la etiqueta de la cabecera): "7 – 13 mar 2027", "28 feb – 6 mar 2027" o "27 dic 2026 – 2 ene 2027".
    await expect(texto(this.pagina, /\d+( [a-z]{3})?( \d{4})? – \d+ [a-z]{3} \d{4}$/)).toBeVisible();
  }

  /** RRHH y Gerencia: elige un departamento (o "Toda la empresa") en el filtro. */
  async filtrarPorDepartamento(nombre: string) {
    await elegirEnDesplegable(this.pagina, this.pagina.locator('body'), 'Departamento', nombre);
  }

  /** Quien no tiene filtro (colaborador, supervisor) no ve el desplegable "Departamento". */
  async esperarSinFiltro() {
    await expect(this.pagina.getByRole('button', { name: /Departamento/ })).toHaveCount(0);
  }
}

/** Tarjeta "Disponibilidad de equipo" de Mi portal (Inicio): el mes de la persona, sin filtro ni semana. */
export class TarjetaDisponibilidad extends CuadriculaDelCalendario {
  /** A 1280 px la columna derecha de Inicio no alcanza para el panel: abre el diálogo. */
  protected readonly modoDetalle = 'dialogo';

  protected async avanzar() {
    await this.pagina.getByRole('button', { name: 'Mes siguiente' }).click();
  }

  protected async retroceder() {
    await this.pagina.getByRole('button', { name: 'Mes anterior' }).click();
  }

  protected async esperarTituloDelMes(fecha: Date) {
    await expect(texto(this.pagina, new RegExp(`Disponibilidad de equipo — ${tituloDelMes(fecha)}`))).toBeVisible();
  }

  async esperarVisible() {
    this.mesVisible = new Date();
    await this.esperarTituloDelMes(this.mesVisible);
  }

  async verCalendarioCompleto() {
    await this.pagina.getByRole('button', { name: 'Ver calendario completo' }).click();
    await expect(texto(this.pagina, 'Quién está fuera y cuándo')).toBeVisible();
  }
}

/** Pantalla "Planilla" (solo RRHH): quincenas y XIII mes. Solo usa los textos fijos del contrato de la API de planilla. */
export class PantallaPlanilla {
  constructor(private readonly pagina: Page) {}

  private get dialogo() {
    return this.pagina.getByRole('alertdialog').or(this.pagina.getByRole('dialog')).first();
  }

  async abrirDesdeMenu() {
    await new PantallaInicio(this.pagina).irA('Planilla quincenal');
    await expect(texto(this.pagina, 'Planilla')).toBeVisible();
    await expect(this.pagina.getByRole('tab', { name: 'Quincenas' })).toBeVisible();
  }

  async abrirPestana(nombre: 'Quincenas' | 'XIII mes') {
    await this.pagina.getByRole('tab', { name: nombre }).click();
  }

  /** Abre el selector con esa etiqueta y elige la opción (en Flutter Web el desplegable es un botón con `etiqueta` en su nombre accesible). */
  private async elegir(etiqueta: string, opcion: string) {
    await this.pagina.getByRole('button', { name: new RegExp(etiqueta) }).first().click();
    await this.pagina.getByRole('menuitem', { name: opcion, exact: true }).or(this.pagina.getByRole('option', { name: opcion, exact: true })).first().click();
  }

  /** Elige año, mes y mitad y pulsa "Generar". `mes` con inicial mayúscula ("Octubre"); `mitad` "Primera quincena" o "Segunda quincena". */
  async generarQuincena(anio: number, mes: string, mitad: 'Primera quincena' | 'Segunda quincena') {
    await this.elegir('Año', String(anio));
    await this.elegir('Mes', mes);
    await this.elegir('Quincena', mitad);
    await this.pagina.getByRole('button', { name: 'Generar', exact: true }).click();
  }

  /** Elige año y partida y pulsa "Generar" en la pestaña "XIII mes". */
  async generarDecimo(anio: number, partida: '1.ª partida' | '2.ª partida' | '3.ª partida') {
    await this.elegir('Año', String(anio));
    await this.elegir('Partida', partida);
    await this.pagina.getByRole('button', { name: 'Generar', exact: true }).click();
  }

  async esperarEtiqueta(etiqueta: string) {
    await expect(texto(this.pagina, etiqueta)).toBeVisible();
  }

  async esperarEstado(estado: 'Borrador' | 'Cerrada') {
    await expect(texto(this.pagina, estado)).toBeVisible();
  }

  async esperarTarjetasDeTotales() {
    for (const tarjeta of ['Ingresos', 'Descuentos', 'Deducciones de ley', 'Neto']) await expect(texto(this.pagina, tarjeta)).toBeVisible();
  }

  /** Fila de la tabla de recibos de esa persona. */
  fila(persona: string) {
    return this.pagina.getByRole('row').filter({ hasText: persona });
  }

  async esperarFila(persona: string) {
    await expect(this.fila(persona).first()).toBeVisible();
  }

  async buscar(contenido: string) {
    await escribirEnCampo(this.pagina, 'Buscar por nombre o departamento', contenido);
  }

  /** Abre el detalle de la persona (clic en su fila). */
  async abrirPersona(persona: string) {
    await this.fila(persona).first().click();
  }

  async esperarTexto(contenido: string | RegExp) {
    await expect(texto(this.pagina, contenido)).toBeVisible();
  }

  async esperarRegistros() {
    await expect(texto(this.pagina, /^\d+ registros?$/)).toBeVisible();
  }

  /** Cierra el diálogo de detalle de una persona ("Volver"). */
  async cerrarDetalle() {
    await this.dialogo.getByRole('button', { name: 'Volver', exact: true }).click();
    await expect(this.dialogo).toHaveCount(0);
  }

  async agregarBono(concepto: string, monto: string) {
    await this.pagina.getByRole('button', { name: 'Agregar bono', exact: true }).click();
    const dialogoBono = this.pagina.getByRole('alertdialog').filter({ has: this.pagina.getByRole('textbox', { name: 'Concepto' }) });
    await expect(dialogoBono).toBeVisible();
    await escribirEnCampo(this.pagina, 'Concepto', concepto, dialogoBono);
    await escribirEnCampo(this.pagina, 'Monto', monto, dialogoBono);
    await dialogoBono.getByRole('button', { name: 'Guardar', exact: true }).click();
    await expect(dialogoBono).toHaveCount(0);
  }

  /** Pulsa "Descargar CSV" y devuelve la descarga. */
  async descargarCsv() {
    const espera = this.pagina.waitForEvent('download');
    await this.pagina.getByRole('button', { name: 'Descargar CSV', exact: true }).click();
    return espera;
  }

  /** Pulsa "Cerrar quincena", confirma el diálogo con su título exacto y espera que se cierre. */
  async cerrarQuincena(tituloDelDialogo: string) {
    await this.pagina.getByRole('button', { name: 'Cerrar quincena', exact: true }).click();
    await expect(this.dialogo).toBeVisible();
    await expect(texto(this.pagina, tituloDelDialogo)).toBeVisible();
    await this.dialogo.getByRole('button', { name: 'Cerrar', exact: true }).click();
    await expect(this.dialogo).toHaveCount(0);
  }
}

/** Pantalla "Mis recibos": los recibos cerrados de la persona y su recibo en pantalla. */
export class PantallaMisRecibos {
  constructor(private readonly pagina: Page) {}

  async abrirDesdeMenu() {
    await new PantallaInicio(this.pagina).irA('Mis recibos');
    await expect(texto(this.pagina, 'Mis recibos')).toBeVisible();
  }

  /** Tarjeta del recibo de esa quincena (por su etiqueta, "1–15 oct 2026"). */
  fila(etiqueta: string) {
    return texto(this.pagina, etiqueta);
  }

  async ver(etiqueta: string) {
    await expect(this.fila(etiqueta)).toBeVisible();
    await this.pagina.getByRole('button', { name: 'Ver', exact: true }).first().click();
    await expect(this.pagina.getByRole('button', { name: 'Descargar PDF', exact: true })).toBeVisible();
  }

  async descargarPdf() {
    const espera = this.pagina.waitForEvent('download');
    await this.pagina.getByRole('button', { name: 'Descargar PDF', exact: true }).click();
    return espera;
  }
}

/** Busca el texto moviendo la pantalla (Flutter solo publica lo que está cerca de la ventana); devuelve si lo vio en algún momento. */
async function buscarRecorriendo(pagina: Page, localizador: Locator): Promise<boolean> {
  if ((await localizador.count()) > 0) return true;
  const viewport = pagina.viewportSize() ?? { width: 1280, height: 800 };
  await pagina.mouse.move(viewport.width / 2, viewport.height / 2);
  for (const sentido of [600, -600]) {
    for (let intento = 0; intento < (sentido > 0 ? 15 : 30); intento++) {
      await pagina.mouse.wheel(0, sentido);
      await pagina.waitForTimeout(100);
      if ((await localizador.count()) > 0) return true;
    }
  }
  return false;
}

/** Pantalla "Panel de Gerencia" (menú Reportes; Gerencia y RRHH). Solo usa los textos fijos del contrato (§3). */
export class PantallaPanelGerencia {
  constructor(private readonly pagina: Page) {}

  async abrirDesdeMenu() {
    await new PantallaInicio(this.pagina).irA('Panel de Gerencia');
    await this.esperarTarjetas();
  }

  async esperarTarjetas() {
    for (const tarjeta of ['Fuera hoy', 'Solicitudes pendientes', 'Saldo mayor a 30 días', 'Saldo negativo']) await this.esperarTexto(tarjeta);
  }

  async esperarSecciones() {
    for (const seccion of ['Ranking por persona', 'Horas extra por departamento', 'Saldos de vacaciones', 'Solicitudes con más de 2 días']) await this.esperarTexto(seccion);
  }

  /** Todas las coincidencias del texto (a diferencia de `texto()`, que devuelve solo la primera). */
  private localizadorDeTexto(contenido: string | RegExp) {
    return this.pagina.getByText(contenido).or(this.pagina.getByLabel(contenido));
  }

  /** Espera que el texto exista en alguna parte del panel (lo busca desplazando la pantalla). */
  async esperarTexto(contenido: string | RegExp) {
    expect(await buscarRecorriendo(this.pagina, this.localizadorDeTexto(contenido)), `no se encontró "${contenido}" en el panel`).toBe(true);
    await expect(texto(this.pagina, contenido)).toBeVisible();
  }

  /** El texto no aparece en ninguna parte del panel (se recorre toda la pantalla; antes hay que esperar algo que sí deba estar). */
  async esperarSinTexto(contenido: string | RegExp) {
    // Con reintentos: justo después de cambiar un filtro todavía puede verse la vista anterior.
    await expect
      .poll(() => buscarRecorriendo(this.pagina, this.localizadorDeTexto(contenido)), { message: `"${contenido}" no debía aparecer en el panel`, timeout: 20_000 })
      .toBe(false);
  }

  /**
   * La persona está en la lista `etiqueta` ("Vacaciones", "Permisos" o "Ausencias") del departamento dado, dentro de la sección "Fuera hoy".
   * Flutter publica la sección como UN solo texto con una línea por dato ("Fuera hoy", "Panel Alfa", "Vacaciones", "Alicia Arias",
   * "Permisos", ...); se lee ese texto y se recorre línea por línea, así cada nombre queda atado a su etiqueta y a su departamento.
   */
  async esperarEnListaDeFueraHoy(departamento: string, etiqueta: 'Vacaciones' | 'Permisos' | 'Ausencias', persona: string) {
    const secciones = this.pagina.getByText(/^Fuera hoy\s+\S/).or(this.pagina.getByLabel(/^Fuera hoy\s+\S/));
    await expect
      .poll(
        async () => {
          if (!(await buscarRecorriendo(this.pagina, secciones))) return false;
          for (const seccion of await secciones.all()) {
            const lineas = ((await seccion.textContent()) ?? (await seccion.getAttribute('aria-label')) ?? '').split('\n').map((l) => l.trim());
            let departamentoActual = '';
            for (let i = 0; i < lineas.length - 1; i++) {
              if (lineas[i] === 'Vacaciones' && i > 0) departamentoActual = lineas[i - 1];
              if (lineas[i] === etiqueta && departamentoActual === departamento && lineas[i + 1].split(', ').includes(persona)) return true;
            }
          }
          return false;
        },
        { message: `"${persona}" no está en "${etiqueta}" de ${departamento} en Fuera hoy`, timeout: 20_000 },
      )
      .toBe(true);
  }

  /** Fila del ranking de esa persona (cualquier fila de tabla que la nombre). */
  filaDelRanking(persona: string) {
    return this.pagina.getByRole('row').filter({ hasText: persona });
  }

  /** Los filtros están arriba: tras recorrer el panel se vuelve al inicio (Flutter no hace scroll solo hacia un botón fuera de la ventana). */
  private async volverArriba() {
    const viewport = this.pagina.viewportSize() ?? { width: 1280, height: 800 };
    await this.pagina.mouse.move(viewport.width / 2, viewport.height / 2);
    for (let paso = 0; paso < 30; paso++) await this.pagina.mouse.wheel(0, -600);
    await this.pagina.waitForTimeout(200);
  }

  /** Elige el departamento y espera la respuesta del panel que lo trae (así no se mira la vista anterior). */
  async elegirDepartamento(opcion: string) {
    const todos = opcion === 'Todos los departamentos';
    await this.volverArriba();
    const respuesta = this.pagina.waitForResponse((r) => r.url().includes('/api/gerencia/panel') && r.url().includes('departamento_id=') !== todos);
    await elegirEnDesplegable(this.pagina, this.pagina.locator('body'), 'Departamento', opcion);
    await respuesta;
  }

  async elegirPeriodo(periodo: { anio: number; mes: number; nombre: string }) {
    await this.volverArriba();
    // La respuesta que importa es la del período completo (año y mes elegidos).
    const respuesta = this.pagina.waitForResponse(
      (r) => r.url().includes('/api/gerencia/panel') && r.url().includes(`anio=${periodo.anio}`) && r.url().includes(`mes=${periodo.mes}`),
    );
    await elegirEnDesplegable(this.pagina, this.pagina.locator('body'), 'Año', String(periodo.anio));
    await elegirEnDesplegable(this.pagina, this.pagina.locator('body'), 'Mes', periodo.nombre);
    await respuesta;
  }
}

/** Pantalla "Auditoría" (menú Reportes; RRHH y Admin): filtros, tabla de eventos y diálogo de detalle. */
export class PantallaAuditoria {
  constructor(private readonly pagina: Page) {}

  private get dialogo() {
    return this.pagina.getByRole('alertdialog').or(this.pagina.getByRole('dialog')).first();
  }

  async abrirDesdeMenu() {
    await new PantallaInicio(this.pagina).irA('Auditoría');
    await expect(this.pagina.getByRole('button', { name: /Persona/ })).toBeVisible();
    await expect(this.pagina.getByRole('button', { name: /Tipo/ })).toBeVisible();
    await expect(this.pagina.getByRole('button', { name: 'Limpiar filtros', exact: true })).toBeVisible();
  }

  /** Elige a la persona por su nombre completo (la opción puede traer también su rol, por eso no se exige igualdad exacta). */
  async filtrarPorPersona(nombreCompleto: string) {
    await elegirEnDesplegable(this.pagina, this.pagina.locator('body'), 'Persona', nombreCompleto, false);
  }

  /** Elige una categoría ("Solicitudes", "Sesión"...) o "Todos los tipos". */
  async filtrarPorTipo(tipo: string) {
    await elegirEnDesplegable(this.pagina, this.pagina.locator('body'), 'Tipo', tipo);
  }

  async limpiarFiltros() {
    await this.pagina.getByRole('button', { name: 'Limpiar filtros', exact: true }).click();
  }

  /** Filas de la tabla que contienen todos esos fragmentos. */
  filas(...fragmentos: (string | RegExp)[]) {
    let filas = this.pagina.getByRole('row');
    for (const fragmento of fragmentos) filas = filas.filter({ hasText: fragmento });
    return filas;
  }

  async esperarFila(...fragmentos: (string | RegExp)[]) {
    await expect(this.filas(...fragmentos).first()).toBeVisible();
  }

  async esperarSinFila(...fragmentos: (string | RegExp)[]) {
    await expect(this.filas(...fragmentos)).toHaveCount(0);
  }

  async esperarTexto(contenido: string | RegExp) {
    await expect(texto(this.pagina, contenido)).toBeVisible();
  }

  /** Abre "Ver" de la fila y exige el título del diálogo (la acción) con las columnas "Antes" y "Después". */
  async verDetalle(accionTexto: string, ...fragmentos: (string | RegExp)[]) {
    await this.filas(accionTexto, ...fragmentos).first().getByRole('button', { name: 'Ver', exact: true }).click();
    await expect(this.dialogo).toBeVisible();
    await expect(this.dialogo.getByText(accionTexto).or(this.dialogo.getByLabel(accionTexto)).first()).toBeVisible();
    await expect(this.dialogo.getByText('Antes').or(this.dialogo.getByLabel('Antes')).first()).toBeVisible();
    await expect(this.dialogo.getByText('Después').or(this.dialogo.getByLabel('Después')).first()).toBeVisible();
  }

  async cerrarDetalle() {
    await this.dialogo.getByRole('button', { name: 'Cerrar', exact: true }).click();
    await expect(this.dialogo).toHaveCount(0);
  }

  /** Una tabla de solo lectura: ningún botón para editar, borrar o modificar eventos. */
  async esperarSoloLectura() {
    for (const accion of ['Editar', 'Eliminar', 'Borrar', 'Modificar']) {
      await expect(this.pagina.getByRole('button', { name: accion })).toHaveCount(0);
    }
  }
}
