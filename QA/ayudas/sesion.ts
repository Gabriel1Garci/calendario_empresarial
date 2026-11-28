// Patrón Ayudante de prueba: entrar como admin sin importar si otra prueba ya le cambió la contraseña.
// Las pruebas comparten una sola base de datos y corren en orden alfabético.

import { type Page } from '@playwright/test';
import { adminContrasenaInicial, adminContrasenaNueva, adminCorreo } from './entorno';
import { PantallaCambiarContrasena, PantallaInicio, PantallaLogin } from './pantallas';

/** Abre la app y entra como admin. Si su contraseña aún es la inicial, la cambia por la definitiva. */
export async function entrarComoAdmin(pagina: Page): Promise<void> {
  const login = new PantallaLogin(pagina);
  await login.abrir();
  await login.iniciarSesion(adminCorreo(), adminContrasenaNueva);

  const inicio = new PantallaInicio(pagina);
  const cambio = new PantallaCambiarContrasena(pagina);
  const saludo = pagina.getByText('Hola, Administrador').or(pagina.getByLabel('Hola, Administrador')).first();
  const loginFallido = pagina.getByText('Correo o contraseña incorrectos.').or(pagina.getByLabel('Correo o contraseña incorrectos.')).first();
  await saludo.or(loginFallido).waitFor();
  if (await saludo.isVisible()) return;

  // La contraseña definitiva aún no existe: es la primera vez que entra el admin en esta base.
  await login.iniciarSesion(adminCorreo(), adminContrasenaInicial());
  await cambio.esperarVisible();
  await cambio.cambiar(adminContrasenaInicial(), adminContrasenaNueva);
  await inicio.esperarSaludo('Administrador', 'Administrador');
}
