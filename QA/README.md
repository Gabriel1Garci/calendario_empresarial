# QA: pruebas de punta a punta

Pruebas con [Playwright](https://playwright.dev) que recorren la aplicación real en un navegador (Chromium), igual que el recorrido manual de la Rebanada 0, más comprobaciones de seguridad. Se guardan en el repositorio y se pueden repetir cuando se quiera.

## Qué cubren

- `pruebas/01-salud-y-seguridad.spec.ts`: la web responde 200 con CSP, `X-Content-Type-Options` y `Referrer-Policy`; `/api/salud`; un login sin `X-Gestio` se rechaza (403 `csrf`); una ruta interna como `/usuarios` entrega la app.
- `pruebas/02-recorrido-admin-colaborador.spec.ts`: el admin inicial entra y cambia su contraseña, la cookie `gl_sesion` es `httpOnly`, el admin falla 6 veces y nunca se bloquea, crea un colaborador; el colaborador entra en otra ventana, cambia su contraseña y no ve el menú Usuarios; falla 5 veces y queda bloqueado; el admin lo desbloquea; el admin crea una persona de RRHH que gestiona Usuarios sin ver al admin y asigna una contraseña temporal al colaborador; el admin se la asigna a RRHH; al final el admin desactiva al colaborador (su sesión se cierra); la auditoría registró todas esas acciones.
- `pruebas/03-consola-sin-errores-csp.spec.ts`: la consola del navegador no muestra violaciones de CSP ni excepciones.
- `pruebas/04-organizacion-rrhh.spec.ts`: el admin crea una persona de RRHH y un supervisor; RRHH ve las cinco opciones de su menú, crea el departamento Ventas, ve rechazado un horario nocturno de 8 h efectivas, guarda 22:00–06:00 (nocturna) y sube los límites a 2/3; el admin ubica al supervisor en Ventas y RRHH lo asigna como supervisor; RRHH ve los feriados precargados del año, agrega Carnaval y lo desactiva, y crea el tipo de permiso Mudanza sin goce; la auditoría registró todo.
- `pruebas/05-solicitudes-y-cupos.spec.ts`: el admin crea a RRHH, una supervisora y dos colaboradores; RRHH crea Operaciones con límites 1/1 y asigna a la supervisora; los dos colaboradores piden el mismo día (vacaciones y permiso de día), la supervisora aprueba ambas (el permiso sin goce) y RRHH las ve en orden de llegada con el total fuera; al aprobar la primera, la segunda vuelve devuelta con su mensaje, no deja elegir el día lleno en el calendario y se reenvía para el día laborable siguiente; la vacación aprobada se cancela; la auditoría registró todo.
- `pruebas/06-saldo-de-vacaciones.spec.ts`: RRHH registra la fecha de ingreso de un colaborador; pide vacaciones con advertencia de saldo negativo, se aprueban, RRHH ajusta el saldo y el colaborador cancela y recupera los días.
- `pruebas/07-usuarios-rrhh.spec.ts`: RRHH no ve al admin ni puede dar los roles RRHH o Admin; crea a una colaboradora, la edita, la desactiva, la reactiva, la desbloquea y le recupera la contraseña; edita a otra persona de RRHH, pero no le pone contraseña ni le cambia el rol; a sí misma no se gestiona.
- `pruebas/08-calendario.spec.ts`: el escenario se arma por la API (`ayudas/api.ts`): RRHH, una supervisora, tres colaboradores de Logística (uno con vacaciones de 8 días con fin de semana en medio, otro con un permiso por horas "Incapacidad CSS"), uno de otro departamento y una persona de Gerencia. En el navegador: el compañero ve las vacaciones (sábado y domingo incluidos) y *Permiso* sin el motivo, también en la respuesta de la API; la supervisora asignada, la propia persona y RRHH ven "Motivo: …"; Gerencia no; la semana muestra las horas; el de otro departamento no ve nada y la API le da 403 si pide el `departamento_id` ajeno; RRHH filtra por departamento; el Admin no tiene menú ni calendario (403 en la API, y `/calendario` por URL muestra Inicio, aunque la barra de direcciones conserva `/calendario`); Mi portal muestra la disponibilidad del equipo, "Ver calendario completo" abre el calendario y atrás vuelve al inicio; RRHH crea vacaciones propias (nacen aprobadas) y la tarjeta se actualiza sola; al cancelar las vacaciones desaparecen del calendario. Con la variable `QA_CAPTURAS` (carpeta) guarda capturas de página completa de las pantallas del calendario.
- `pruebas/09-ausencias-y-horas-extra.spec.ts`: el escenario se arma por la API: RRHH (Hilda), una supervisora, dos colaboradores de Mantenimiento (Paola, con fecha de ingreso antigua y salario 880, y Mauro) y una persona de Gerencia. Las fechas son los últimos cuatro días laborables ya pasados (`ultimosDiasLaborablesPasados` en `ayudas/fechas.ts`). En el navegador: Paola registra una ausencia (queda *Por validar*); la pestaña *Ausencias y tardanzas* de Aprobaciones (solo RRHH) muestra el contador, RRHH la marca *Justificada* y el contador baja a 0; Paola la ve *Justificada*; RRHH registra una tardanza de Paola (08:45, 45 minutos) como *Injustificada*, una segunda incidencia el mismo día muestra el error de la API y Paola ve la tardanza registrada por RRHH; Paola registra horas extra de 17:00 a 20:00 (el desglose tiene 1 h diurna a 1.25 y 2 h nocturnas a 1.50, B/. 21.25) y otras que se rechazan; la supervisora (sin pestaña de ausencias) ve el desglose, aprueba y rechaza con motivo, y Paola ve ese motivo; RRHH ve el desglose con montos y confirma; Paola ve *Mi ausencia* en su calendario (con su motivo) y Mauro ve *Ausencia* sin el motivo, también en la respuesta de `/api/calendario` (sin tardanza ni horas extra), mientras que la supervisora y RRHH sí lo reciben; Gerencia no tiene el menú *Registros*, RRHH solo tiene *Ausencias y tardanzas* y no entra a `/horas-extra` (ni la API se lo permite); las pantallas nuevas no dejan errores de consola ni violaciones de CSP; la auditoría guarda a RRHH, a Paola y a la supervisora, y que RRHH actuó en nombre de Paola (`ayudas/auditoria.ts`). Con `QA_CAPTURAS` guarda capturas de página completa de las pantallas nuevas.
- `pruebas/10-planilla.spec.ts`: el escenario se arma por la API (RRHH Pilar, la colaboradora Marta con salario 880 y Gael de Gerencia) y los hechos ya decididos de octubre de 2026 (3 días de vacaciones aprobadas, una ausencia injustificada y 3 h extra confirmadas con su desglose) se **siembran con SQL** en la base aislada de QA (`ayudas/registros-pasados.ts`), porque la API no deja registrar hechos de más de 60 días atrás; cada valor de esas sentencias se valida con una expresión regular estricta y la ayuda reutiliza el `docker compose exec` de `ayudas/auditoria.ts` (proyecto `gestio-qa`, nunca la base real). Como la planilla exige salario y departamento de todas las personas activas, la ayuda también completa los de las personas de las pruebas anteriores. En el navegador: RRHH genera la quincena 1–15 oct 2026, revisa a Marta y su trazabilidad (*N registros*), agrega un bono, descarga el CSV (`planilla-2026-10-01.csv`, con BOM UTF-8, la cédula y el departamento `=2+2 Pruebas` sembrado por SQL, neutralizado con `'`) y cierra con confirmación; Marta ve su recibo en *Mis recibos* y descarga el PDF (`recibo-2026-10-01-<cédula>.pdf`, empieza con `%PDF`); una ausencia decidida después del cierre aparece como *Ajuste de quincena anterior* al generar la 16–31 oct 2026; RRHH genera la 2.ª partida del XIII mes; Gerencia no ve el menú *Planilla* ni la API se lo permite; sin errores de consola ni violaciones de CSP.
- `pruebas/13-ajustes.spec.ts`: el escenario se arma por la API (RRHH Teodora, el departamento Ajustes, el supervisor Tomás que crea RRHH y la colaboradora Úrsula). El Admin, con la ventana a 1366×768, ve "Contraseña temporal" en las filas de no-Admin sin desbordar (caja del botón dentro de la ventana y `scrollWidth <= innerWidth`) y se la asigna al supervisor, que debe cambiarla al entrar; RRHH crea un feriado de tres días (una fila por día), ve rechazado un rango que choca (nombra la fecha) y crea uno *Se repite cada año* que aparece en el año siguiente con *Cada año* y no en el anterior; la colaboradora pide un permiso por horas de tres días (`DD/MM/AAAA al DD/MM/AAAA, 09:00–11:00`), lo aprueban el supervisor y RRHH.

- `pruebas/14-nombre-empresa.spec.ts`: el escenario se arma por la API (RRHH Nora). RRHH guarda *Nombre de la empresa* = `Comercial Istmo S.A.` en Catálogos → Parámetros de planilla y, sin recargar, la barra y el título de la pestaña lo muestran; al cerrar sesión la pantalla de inicio de sesión (y una ventana nueva) lo muestra, y `GET /api/empresa` sin cookie da `{"nombre":"Comercial Istmo S.A."}`. Al terminar (`afterAll`, aunque falle) devuelve los parámetros de planilla originales por la API.

Son 14 recorridos (el reporte da el total de pruebas).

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
