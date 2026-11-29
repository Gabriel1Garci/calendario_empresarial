// Patrón Ayudante de prueba: guarda una captura de página completa solo si la corrida define QA_CAPTURAS (carpeta de salida).
// Sin la variable no hace nada, así las corridas normales no dejan archivos. Flutter pinta en un canvas con su propio
// desplazamiento, por eso se agranda la ventana mientras se captura (si no, "página completa" sería solo lo visible).

import { type Page } from '@playwright/test';
import path from 'node:path';

/** Guarda `<QA_CAPTURAS>/<nombre>.png` con la ventana al `ancho` pedido y bastante alta; luego devuelve la ventana a su tamaño. */
export async function capturar(pagina: Page, nombre: string, ancho = 1280, alto = 2400): Promise<void> {
  const carpeta = process.env.QA_CAPTURAS;
  if (!carpeta) return;
  const original = pagina.viewportSize() ?? { width: 1280, height: 720 };
  await pagina.setViewportSize({ width: ancho, height: alto });
  // Dos cuadros de animación para que Flutter termine de reacomodar antes de fotografiar.
  await pagina.evaluate(() => new Promise<void>((listo) => requestAnimationFrame(() => requestAnimationFrame(() => listo()))));
  await pagina.screenshot({ path: path.join(carpeta, `${nombre}.png`), fullPage: true });
  await pagina.setViewportSize(original);
}
