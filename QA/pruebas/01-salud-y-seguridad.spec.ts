// Prueba de punta a punta: salud del sistema y cabeceras de seguridad (nginx + API).
// No necesita navegador: usa el cliente HTTP de Playwright contra http://localhost:8081.

import { expect, test } from '@playwright/test';

test.describe('Salud y seguridad', () => {
  test('la página principal responde 200 con las cabeceras de seguridad', async ({ request }) => {
    const respuesta = await request.get('/');
    expect(respuesta.status()).toBe(200);
    const cabeceras = respuesta.headers();
    expect(cabeceras['content-security-policy']).toContain("default-src 'self'");
    expect(cabeceras['content-security-policy']).toContain("frame-ancestors 'none'");
    expect(cabeceras['x-content-type-options']).toBe('nosniff');
    expect(cabeceras['referrer-policy']).toBe('same-origin');
  });

  test('la API de salud responde ok', async ({ request }) => {
    const respuesta = await request.get('/api/salud');
    expect(respuesta.status()).toBe(200);
    expect(await respuesta.json()).toEqual({ estado: 'ok' });
  });

  test('un login sin la cabecera X-Gestio se rechaza por CSRF', async ({ request }) => {
    const respuesta = await request.post('/api/auth/login', {
      data: { correo: 'nadie@gestio.test', contrasena: 'cualquiera' },
    });
    expect(respuesta.status()).toBe(403);
    expect((await respuesta.json()).error).toBe('csrf');
  });

  test('una ruta interna como /usuarios entrega la aplicación', async ({ request }) => {
    const respuesta = await request.get('/usuarios');
    expect(respuesta.status()).toBe(200);
    expect(await respuesta.text()).toContain('flutter_bootstrap.js');
  });
});
