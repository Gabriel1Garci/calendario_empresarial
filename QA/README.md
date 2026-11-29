# QA: pruebas de punta a punta

Pruebas con [Playwright](https://playwright.dev) que recorren la aplicación real en un navegador (Chromium), igual que el recorrido manual de la Rebanada 0, más comprobaciones de seguridad. Se guardan en el repositorio y se pueden repetir cuando se quiera.

## Qué cubren

- `pruebas/01-salud-y-seguridad.spec.ts`: la web responde 200 con CSP, `X-Content-Type-Options` y `Referrer-Policy`; `/api/salud`; un login sin `X-Gestio` se rechaza (403 `csrf`); una ruta interna como `/usuarios` entrega la app.
- `pruebas/02-recorrido-admin-colaborador.spec.ts`: el admin inicial entra y cambia su contraseña, la cookie `gl_sesion` es `httpOnly`, el admin falla 6 veces y nunca se bloquea, crea un colaborador; el colaborador entra en otra ventana, cambia su contraseña y no ve el menú Usuarios; falla 5 veces y queda bloqueado; el admin lo desbloquea; el admin crea una persona de RRHH que gestiona Usuarios sin ver al admin y asigna una contraseña temporal al colaborador; el admin se la asigna a RRHH; al final el admin desactiva al colaborador (su sesión se cierra); la auditoría registró todas esas acciones.
- `pruebas/03-consola-sin-errores-csp.spec.ts`: la consola del navegador no muestra violaciones de CSP ni excepciones.
- `pruebas/04-organizacion-rrhh.spec.ts`: el admin crea una persona de RRHH y un supervisor; RRHH ve las cinco opciones de su menú, crea el departamento Ventas, ve rechazado un horario nocturno de 8 h efectivas, guarda 22:00–06:00 (nocturna) y sube los límites a 2/3; el admin ubica al supervisor en Ventas y RRHH lo asigna como supervisor; RRHH ve los feriados precargados de 2026, agrega Carnaval y lo desactiva, y crea el tipo de permiso Mudanza sin goce; la auditoría registró todo.
- `pruebas/05-solicitudes-y-cupos.spec.ts`: el admin crea a RRHH, una supervisora y dos colaboradores; RRHH crea Operaciones con límites 1/1 y asigna a la supervisora; los dos colaboradores piden el mismo día (vacaciones y permiso de día), la supervisora aprueba ambas (el permiso sin goce) y RRHH las ve en orden de llegada con el total fuera; al aprobar la primera, la segunda vuelve devuelta con su mensaje, no deja elegir el día lleno en el calendario y se reenvía para el día laborable siguiente; la vacación aprobada se cancela; la auditoría registró todo.
- `pruebas/06-saldo-de-vacaciones.spec.ts`: RRHH registra la fecha de ingreso de un colaborador; pide vacaciones con advertencia de saldo negativo, se aprueban, RRHH ajusta el saldo y el colaborador cancela y recupera los días.
- `pruebas/07-usuarios-rrhh.spec.ts`: RRHH no ve al admin ni puede dar los roles RRHH o Admin; crea a una colaboradora, la edita, la desactiva, la reactiva, la desbloquea y le recupera la contraseña; edita a otra persona de RRHH, pero no le pone contraseña ni le cambia el rol; a sí misma no se gestiona.
- `pruebas/08-calendario.spec.ts`: el escenario se arma por la API (`ayudas/api.ts`): RRHH, una supervisora, tres colaboradores de Logística (uno con vacaciones de 8 días con fin de semana en medio, otro con un permiso por horas "Incapacidad CSS"), uno de otro departamento y una persona de Gerencia. En el navegador: el compañero ve las vacaciones (sábado y domingo incluidos) y *Permiso* sin el motivo, también en la respuesta de la API; la supervisora asignada, la propia persona y RRHH ven "Motivo: …"; Gerencia no; la semana muestra las horas; el de otro departamento no ve nada y la API le da 403 si pide el `departamento_id` ajeno; RRHH filtra por departamento; el Admin no tiene menú ni calendario (403 en la API, y `/calendario` por URL muestra Inicio, aunque la barra de direcciones conserva `/calendario`); Mi portal muestra la disponibilidad del equipo, "Ver calendario completo" abre el calendario y atrás vuelve al inicio; RRHH crea vacaciones propias (nacen aprobadas) y la tarjeta se actualiza sola; al cancelar las vacaciones desaparecen del calendario. Con la variable `QA_CAPTURAS` (carpeta) guarda capturas de página completa de las pantallas del calendario.

## Requisitos

- Node 24 con `corepack` (se usa pnpm a través de corepack; no se usa npm).
- Docker Desktop.
- Flutter 3.50.1 (la web se compila en cada corrida).
- La primera vez: `cd QA; corepack pnpm@12.23.0 install; corepack pnpm@12.23.0 exec playwright install chromium`.

## Cómo correrlas

Desde la raíz del repositorio:

    .\QA\correr.ps1              # rápido, sin ventana
    .\QA\correr.ps1 -Ver         # navegador visible y lento (400 ms por acción) para mirar el flujo
    .\QA\correr.ps1 -Interfaz    # modo interfaz de Playwright
    .\QA\correr.ps1 -Conservar   # no apaga la pila de QA al terminar (queda en http://localhost:8081)

El script compila la web, genera credenciales, levanta la pila de QA, corre las pruebas, apaga la pila y termina con el resultado de las pruebas como código de salida.

## Pila aislada y credenciales

Las pruebas nunca usan los datos reales. `correr.ps1` levanta un proyecto de Docker aparte (`gestio-qa`) con web en el puerto 8081 y MariaDB en el 3307, con sus propios volúmenes (`QA/docker-compose.qa.yml` reemplaza los puertos del compose normal). No lee el `.env` real: en cada corrida genera contraseñas al azar en `QA/.env.qa` (ignorado por git; `QA/.env.qa.example` solo muestra el formato) y al final borra la base de QA con `down -v`. Como todas las pruebas salen de una sola IP, sube el límite de logins por minuto con `LIMITE_LOGIN_POR_MINUTO=200` (en producción es 10).

## Reporte

Después de cada corrida queda el reporte HTML en `QA/reporte/index.html`. Para abrirlo:

    cd QA; corepack pnpm@12.23.0 exec playwright show-report reporte

Si una prueba falla se guardan captura, video y traza en `QA/test-results/`.

## Agregar una prueba

1. Crea `QA/pruebas/NN-nombre.spec.ts` (los archivos corren en orden alfabético).
2. Empieza con un comentario de cabecera que diga el patrón ("Prueba de punta a punta").
3. Usa las clases de `QA/ayudas/pantallas.ts` (`PantallaLogin`, `PantallaUsuarios`, ...) y agrega ahí las pantallas nuevas, para que la prueba se lea como el recorrido manual.
4. Para teclear en un campo de Flutter usa `escribirEnCampo` (`QA/ayudas/campos.ts`): Flutter pinta en un canvas y la app activa el árbol de accesibilidad (`main.dart`) para que Playwright vea botones y campos por su rol y etiqueta.
5. Para preparar datos sin pasar por pantallas (usuarios, departamentos, solicitudes) usa `QA/ayudas/api.ts`: prueba por pantalla solo lo que es de pantalla.
