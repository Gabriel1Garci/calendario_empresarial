# Gestio Libre

Aplicación web para **una sola empresa** en Panamá: vacaciones, permisos, ausencias, horas extra y planilla quincenal. Es un proyecto universitario de Tópicos Especiales (entrega: 14 de diciembre de 2026).

## Qué existe hasta la Rebanada 0

- Inicio y cierre de sesión (con bloqueo tras 5 intentos fallidos; el Admin nunca se bloquea).
- Cambio de contraseña y contraseña temporal asignada por RRHH o por el Admin (el Admin puede dársela a cualquier usuario; RRHH, a quienes gestiona), porque no hay recuperación por correo.
- Gestión de usuarios (crear, editar, activar, desactivar, desbloquear) para el Admin y para RRHH. RRHH no ve al Admin, no se gestiona a sí misma y no da ni quita el rol RRHH.
- Auditoría de las acciones importantes.

Vacaciones, permisos, ausencias, horas extra y planilla se construirán en las siguientes rebanadas.

## Qué puede hacer RRHH (Rebanada 1: organización)

- Departamentos: crear, editar y asignar supervisor; subir los límites de ausencias por día y por hora; definir el horario base (días, entrada, salida y almuerzo, validado contra el máximo legal de horas efectivas).
- Feriados: ya vienen precargados los de Panamá (se repiten cada año); RRHH puede agregar, editar y desactivar. Un feriado nuevo puede ser de varios días (*Desde* y *Hasta*, hasta 31 días: se crea una fila por día, todo o nada) y puede marcarse *Se repite cada año*: aparece desde su año en adelante con la etiqueta *Cada año*. Un feriado del 29 de febrero no puede repetirse.
- Catálogos: tipos de permiso (con o sin goce), motivos de ausencia y tardanza, y los recargos de horas extra.

Las solicitudes de vacaciones y permisos llegan en la Rebanada 2; ausencias y horas extra, en las siguientes.

## Qué pueden hacer todos (Rebanada 2: solicitudes y cupos)

- Colaboradores, supervisores y RRHH piden vacaciones, permisos de día y permisos por horas desde *Mis solicitudes* (el permiso por horas puede abarcar varios días, con *Fecha de fin* opcional: la misma franja cada día laborable); el calendario bloquea los días y las franjas que ya alcanzaron el límite del departamento.
- Aprobación en dos niveles: el supervisor da el primer visto bueno (y decide si el permiso es con o sin goce) y RRHH aprueba o rechaza con motivo, viendo el orden de llegada y el total de personas fuera. Las de un supervisor o de un departamento sin supervisor van directo a RRHH, y las de RRHH se autoaprueban.
- Devolución automática: si al aprobar una solicitud se llena el día o la franja, las demás pendientes de ese cupo vuelven *Devueltas* con un aviso y la persona las ajusta y reenvía.
- Cada persona puede cancelar sus solicitudes pendientes, devueltas o aprobadas que aún no empiezan.

## Qué puede hacer cada quien (Rebanada 3: saldo de vacaciones)

- Colaboradores, supervisores y RRHH ven *Mi portal* en Inicio: sus días *Disponibles*, *Acumulados*, *Tomados* y *En trámite*, los ajustes de RRHH con su motivo, sus últimas solicitudes y accesos rápidos. Si RRHH aún no registra su fecha de ingreso, el portal lo avisa y todavía no acumulan días.
- Al pedir vacaciones, el formulario muestra los días solicitados y, si el saldo quedaría negativo, advierte *Saldo actual: 10. Solicita: 15. Quedaría en −5.* La advertencia no bloquea: se pueden pedir vacaciones adelantadas.
- Supervisores y RRHH ven la misma advertencia en la columna *Saldo* de sus bandejas y en el diálogo de aprobar; aprobar con saldo negativo se permite.
- RRHH usa *Organización* → *Empleados*: busca por nombre o cédula, ve el saldo de cada persona, registra su fecha de ingreso y salario (*Datos laborales*, no en su propia fila) y hace ajustes manuales de saldo (*Ajustar saldo*, con días y motivo; quedan en el historial y en la auditoría).
- Al cancelar una vacación aprobada, los días vuelven al saldo.

Las ausencias, tardanzas y horas extra se registran desde el menú *Registros* (Rebanada 5) y alimentan la planilla (Rebanada 6, más abajo).

## Quién está fuera (Rebanada 4: calendario)

- La pantalla *Calendario* (menú) muestra por mes o por semana quién está fuera: colaboradores y supervisores ven su departamento; RRHH y Gerencia, toda la empresa con filtro por departamento. El Admin no tiene calendario.
- Solo aparecen las solicitudes aprobadas. Las vacaciones se pintan todos los días del rango (también fines de semana y feriados); los permisos, solo los días que ocupan cupo. Al tocar un día se ve la lista completa, y en la semana, las horas de cada permiso.
- Privacidad: los compañeros y Gerencia ven *Permiso*, sin el motivo. El motivo lo ven la propia persona, su supervisor asignado y RRHH. Lo decide la API: el dato ni siquiera viaja.
- *Mi portal* trae la tarjeta *Disponibilidad de equipo* con el mes del departamento (RRHH, de toda la empresa) y el enlace *Ver calendario completo*; se actualiza sola al enviar una solicitud.
- Si se mira un departamento concreto, los días sin cupo se marcan como llenos.

## Planilla y recibos (Rebanada 6)

Menú **Planilla**: *Planilla quincenal* (solo RRHH) y *Mis recibos* (colaboradores, supervisores y RRHH). Gerencia y Admin no los ven. Todo número de planilla y de recibo se muestra con 2 decimales.

- **Planilla quincenal (solo RRHH):** genera una quincena ya pasada (1–15 o 16–fin de mes), con totales, avisos (sin salario, neto negativo) y la tabla por persona; al abrir una persona se ven sus líneas y, en cada una, cuántos registros la componen (*N registros*). Se puede *Recalcular* cuantas veces haga falta y agregar, editar o quitar **bonos** mientras es borrador. *Descargar CSV* baja `planilla-<inicio>.csv`. *Cerrar* (con confirmación) la deja **inmutable**.
- **Ajustes tardíos:** si un registro se decide después del cierre, la quincena cerrada no cambia: el ajuste entra en la siguiente como *Ajustes a favor* o *Ajustes en contra*, sin compensarse. Las horas extra se pagan completas y las tardanzas y ausencias se descuentan aparte, nunca se netean.
- **XIII mes (solo RRHH, pestaña dentro de Planilla):** tres partidas al año: 16-dic → 15-abr, 16-abr → 15-ago y 16-ago → 15-dic. Cada persona recibe lo devengado ÷ 12, con CSS 7.25 %, sin seguro educativo e ISR 0 (todo configurable). Las quincenas anteriores a la app se estiman. Descarga `planilla-xiii-<inicio>.csv`; no admite bonos.
- **Mis recibos:** cada persona ve solo sus recibos de planillas **cerradas** y descarga el PDF `recibo-<inicio>-<cedula>.pdf`.
- **Parámetros de planilla:** nueva sección en *Catálogos* (RRHH) con CSS, seguro educativo, tabla de ISR, XIII mes y datos de la empresa.
- **Tardanza máxima de 6 horas:** un retraso mayor se registra como ausencia.

## Panel de Gerencia y auditoría (Rebanada 7)

Menú **Reportes**: *Panel de Gerencia* (Gerencia y RRHH) y *Auditoría* (RRHH y Admin). Las dos pantallas son de solo lectura.

- **Panel de Gerencia:** filtros de departamento, año y mes. Muestra quién está **fuera hoy** por departamento (vacaciones, permisos y ausencias, sin el tipo de permiso ni el motivo), el **ranking por persona** del mes (días de ausencia justificada e injustificada, tardanzas y sus minutos, días y horas de permiso), las **horas extra por departamento** pagadas en quincenas cerradas, los **saldos** de más de 30 días y negativos, y las **solicitudes pendientes** con las que llevan más de 2 días (48 horas) sin respuesta. El mes solo cambia el ranking y las horas extra; lo demás es el estado de hoy.
- **Auditoría:** tabla de eventos, del más reciente al más antiguo, con filtros por persona (lo que hizo, lo hecho a su nombre o sobre su usuario), tipo (sesión, usuarios, organización, solicitudes, ausencias y tardanzas, horas extra, saldo, planilla) y fechas en hora de Panamá. *Ver* muestra el valor anterior y el nuevo. Nadie puede editarla ni borrarla. **RRHH no ve los eventos del Admin**; el Admin lo ve todo.

## Tecnologías

- **API:** Rust (Axum + SQLx), todo el backend corre en Docker.
- **Base de datos:** MariaDB 11.4.
- **Web:** Flutter, servida por nginx.

## Requisitos (Windows)

- Git
- Docker Desktop
- Flutter 3.50.1

No hace falta instalar Rust: se usa dentro de Docker.

## Comandos

1. Copiar `.env.example` a `.env` y completarlo (nunca se sube al repositorio).
2. Levantar la base de datos:

       docker compose up -d mariadb

3. Pruebas de la API:

       docker compose run --rm rust cargo test

   Las pruebas de Rust se corren en Docker: Smart App Control de Windows bloquea los ejecutables de prueba compilados fuera de él.

   Revisión de estilo con clippy (la primera vez instala el componente dentro del contenedor):

       docker compose run --rm rust sh -c "rustup component add clippy && cargo clippy --all-targets -- -D warnings"

4. Revisión de dependencias con cargo-deny (la primera vez se instala en el volumen persistente; hace falta `git` dentro del contenedor):

       docker compose run --rm rust sh -c "cargo install --locked --root /target/herramientas cargo-deny"
       docker compose run --rm rust sh -c "apt-get update -qq && apt-get install -y -qq git ca-certificates && /target/herramientas/bin/cargo-deny check"

   Dos avisos (RUSTSEC-2023-0071 de `rsa` y RUSTSEC-2026-0543 de `chrono`) se ignoran a propósito; las razones están en `api/deny.toml`.

5. Compilar la web (desde la raíz del repositorio):

       Push-Location app; flutter build web --release --no-web-resources-cdn; Pop-Location

6. Levantar todo:

       docker compose up -d --build

7. Abrir http://localhost:8080
8. Pruebas y análisis de Flutter, dentro de Docker (desde el 2026-12-05 Smart App Control de Windows bloquea `flutter_tester.exe`; la primera vez construye la imagen `gestio-flutter:3.50.1`):

       docker compose run --rm flutter sh -c "flutter pub get && flutter test && flutter analyze"

   `flutter build web` sigue funcionando fuera de Docker (paso 5).
   Docker Compose exige las variables de `.env` aunque este servicio no use la base: en un worktree sin `.env`, antepón `MARIADB_ROOT_PASSWORD=x MARIADB_PASSWORD=x` (Git Bash).

## Recorrido manual

Desde una base de datos vacía. Usa una ventana privada distinta por persona. Detrás de Docker todas las ventanas
comparten una sola IP y el login admite 10 intentos por minuto y por IP: si ves "demasiados intentos", espera un minuto.

1. Se levanta todo.
2. El admin inicial entra y cambia su contraseña. Aunque falle su contraseña muchas veces, el Admin nunca queda bloqueado.
3. Crea un colaborador.
4. El colaborador entra en otra ventana privada y cambia su contraseña.
5. Falla 5 veces y queda bloqueado.
6. El admin lo desbloquea y el colaborador vuelve a entrar.
7. El admin crea una persona de Recursos Humanos, que entra en una tercera ventana y cambia su contraseña. En "Usuarios" gestiona a los demás, pero no ve al Admin ni tiene botones en su propia fila.
8. RRHH le asigna una contraseña temporal al colaborador ("Contraseña temporal" en su fila). Recarga la ventana del colaborador: vuelve al login y, al entrar con la temporal, debe cambiarla.
9. El admin le asigna una contraseña temporal a la persona de RRHH (el Admin puede hacerlo con cualquier usuario que no sea Admin).
10. El admin desactiva al colaborador y su sesión se cierra: recarga la ventana del colaborador y termina en el login.
11. La auditoría muestra todas esas acciones: el Admin entra a *Reportes* → *Auditoría* y filtra por la persona o por el tipo *Usuarios* o *Sesión*.

## Pruebas de punta a punta

Las pruebas con Playwright están en `QA/`: `.\QA\correr.ps1` (agrega `-Ver` para mirar el flujo en un navegador). Detalles en [QA/README.md](QA/README.md).

## Documentación

Las especificaciones están en `docs/superpowers/specs` y los planes en `docs/superpowers/plans`.
