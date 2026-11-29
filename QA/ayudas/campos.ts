// Patrón Objeto de página (Page Object): ayudas para escribir en los campos de Flutter web.
// Flutter pinta en un canvas; el campo real aparece en el DOM solo cuando recibe el foco, y
// `fill()` de Playwright no funciona con él. Por eso se hace clic, se espera el foco y se teclea.

import { type Locator, type Page } from '@playwright/test';

/**
 * Escribe `texto` en el campo con esa etiqueta, reemplazando lo que hubiera, y verifica el resultado.
 * `dentroDe` limita la búsqueda (por ejemplo a un diálogo) cuando otro elemento comparte la etiqueta.
 */
export async function escribirEnCampo(pagina: Page, etiqueta: string, texto: string, dentroDe?: Locator): Promise<void> {
  await (dentroDe ?? pagina).getByLabel(etiqueta, { exact: true }).click();
  // Sin esperar a que el foco sea de ESE campo, Flutter pierde las primeras letras tecleadas.
  await pagina.waitForFunction(
    (nombre) => (document.activeElement instanceof HTMLInputElement || document.activeElement instanceof HTMLTextAreaElement) && document.activeElement.getAttribute('aria-label') === nombre,
    etiqueta,
  );
  // Hasta 3 intentos: si el campo no quedó exactamente igual, se borra y se vuelve a teclear.
  for (let intento = 1; intento <= 3; intento++) {
    await pagina.keyboard.press('Control+A');
    await pagina.keyboard.type(texto, { delay: 10 });
    const valorEscrito = await pagina.evaluate(() => (document.activeElement as HTMLInputElement | HTMLTextAreaElement).value);
    if (valorEscrito === texto) return;
  }
  // No se imprime el valor (puede ser una contraseña), solo la etiqueta.
  throw new Error(`El campo "${etiqueta}" no quedó con el texto esperado tras 3 intentos.`);
}

/**
 * Localiza un texto de la pantalla. Flutter publica unos textos como contenido y otros como etiqueta
 * de accesibilidad (aria-label); se aceptan los dos para que las pruebas no dependan de ese detalle.
 */
export function texto(pagina: Page, contenido: string | RegExp): Locator {
  return pagina.getByText(contenido).or(pagina.getByLabel(contenido)).first();
}
