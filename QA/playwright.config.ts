// Patrón Configuración desde el entorno: todo lo variable (ver, velocidad) llega por variables de entorno.
// QA/correr.ps1 las define; así la misma configuración sirve para correr rápido o para mirar el flujo.

import { defineConfig, devices } from '@playwright/test';

const verNavegador = process.env.QA_VER === '1';

export default defineConfig({
  testDir: './pruebas',
  // Una sola base de datos de QA: las pruebas se ejecutan una tras otra.
  workers: 1,
  fullyParallel: false,
  timeout: 60_000,
  expect: { timeout: 10_000 },
  reporter: [['list'], ['html', { outputFolder: 'reporte', open: 'never' }]],
  outputDir: 'test-results',
  use: {
    baseURL: 'http://localhost:8081',
    headless: !verNavegador,
    launchOptions: { slowMo: verNavegador ? 400 : 0 },
    screenshot: 'only-on-failure',
    trace: 'retain-on-failure',
    video: 'retain-on-failure',
    locale: 'es',
  },
  projects: [{ name: 'chromium', use: { ...devices['Desktop Chrome'], viewport: { width: 1280, height: 800 } } }],
});
