# Gestio Libre

Aplicación web para **una sola empresa en Panamá** que maneja vacaciones, permisos, ausencias, tardanzas, horas
extra y la planilla quincenal con recibo en PDF.

- **Demo en línea:** https://gestion-libre.westus2.cloudapp.azure.com
- **Proyecto Final de Tópicos Especiales II**, U.T.P. — F.I.S.C., grupo 1GS-242, II semestre 2026.
  Construido con IA generativa y multiagentes: ver el [AI Development Log](docs/AI-DEVELOPMENT-LOG.md).

## El problema

En una empresa pequeña las vacaciones y los permisos se piden por mensaje, los aprueba quien esté, y nadie sabe si
un departamento se queda sin gente. A fin de quincena, RRHH arma la planilla a mano a partir de esos mensajes.

Gestio Libre lleva todo eso en un solo lugar:
- impide que un departamento quede por debajo de su personal mínimo;
- calcula el saldo de vacaciones desde la fecha de ingreso;
- genera una planilla en la que cada cifra se puede rastrear hasta el registro aprobado que la originó.

## Roles

| Rol | Qué hace |
|---|---|
| **Colaborador** | Pide vacaciones y permisos, reporta ausencias, tardanzas y horas extra, ve su saldo, el calendario de su departamento y sus recibos |
| **Supervisor** | Lo mismo, y da el primer visto bueno a las solicitudes de su departamento |
| **RRHH** | Aprueba en segundo nivel, gestiona usuarios, departamentos, feriados y catálogos, y genera y cierra la planilla |
| **Gerencia** | Panel de solo lectura con quién está fuera, ranking de ausencias, horas extra y pendientes |
| **Admin** | Gestiona usuarios y consulta toda la auditoría |

## Funcionalidades

### Usuarios y seguridad
- Inicio de sesión con cookie segura. La cuenta se bloquea tras 5 intentos fallidos, salvo la del Admin, que nunca se bloquea.
- Cambio obligatorio de la contraseña inicial.
- Contraseñas temporales asignadas por RRHH o por el Admin, porque no hay recuperación por correo.
- RRHH gestiona a las personas: crear, editar, activar, desactivar y desbloquear. No ve al Admin, no se gestiona a
  sí misma y no da ni quita el rol RRHH.

### Organización (RRHH)
- **Departamentos:**
  - supervisor asignado;
  - dos límites de personas fuera: por día y por franja horaria;
  - horario base con vigencia, validado contra el máximo legal.
- **Feriados:** los de Panamá vienen precargados. RRHH puede agregar feriados de varios días (*Desde*/*Hasta*) y
  marcarlos como *Se repite cada año*.
- **Catálogos:**
  - tipos de permiso, con o sin goce;
  - motivos de ausencia y tardanza;
  - recargos de horas extra;
  - parámetros de planilla y nombre de la empresa.

### Solicitudes y cupos
- **Qué se puede pedir:**
  - vacaciones;
  - permiso de día;
  - permiso por horas, que puede repetirse en varios días.
- **Bloqueo de cupos:** el calendario del formulario no deja elegir los días ni las franjas que ya llenaron el
  límite del departamento.
- **Aprobación en dos niveles:** supervisor → RRHH. Las solicitudes de un supervisor o de un departamento sin
  supervisor van directo a RRHH, y las de RRHH se autoaprueban.
- **Devolución automática:** si al aprobar una solicitud se llena el cupo, las pendientes que compiten por él vuelven
  como *Devueltas*, con un aviso.
- **Cancelación:** se pueden cancelar las solicitudes pendientes, devueltas o aprobadas que aún no empiezan.

### Saldo de vacaciones
- *Mi portal* muestra los días disponibles, acumulados, tomados y en trámite.
- El saldo se calcula a partir de la fecha de ingreso, nunca se guarda.
- Si una solicitud deja el saldo negativo, se advierte pero no se bloquea.
- RRHH puede hacer ajustes manuales, con un motivo que queda en el historial.

### Calendario
- Vista de mes o de semana con quién está fuera.
- Colaboradores y supervisores ven su departamento; RRHH y Gerencia, toda la empresa.
- **Privacidad:** el motivo de un permiso solo lo ven la persona, su supervisor asignado y RRHH. Lo decide la API:
  para los demás, el dato ni se envía.

### Ausencias, tardanzas y horas extra
- Las registra la persona, o RRHH en su nombre. RRHH las valida.
- Las horas extra pasan por supervisor → RRHH.
- **Cálculo de horas extra:**
  - registros que cruzan la medianoche;
  - tramos diurnos y nocturnos;
  - días de descanso y feriados;
  - recargos según los arts. 33 y 36 del Código de Trabajo, con aviso cuando se pasa el tope legal.

### Planilla y recibos
- **Planilla quincenal** (solo RRHH):
  - generar, recalcular, agregar bonos, descargar CSV y cerrar;
  - una vez cerrada es **inmutable**;
  - si un registro se decide después del cierre, entra como ajuste en la siguiente quincena.
- **XIII mes:** las tres partidas del año, con sus deducciones configurables.
- **Mis recibos:** cada persona descarga en PDF sus recibos de las planillas cerradas.
- **Trazabilidad:** cada línea del recibo muestra cuántos registros aprobados la componen.

### Panel de Gerencia y auditoría
- **Panel de Gerencia** (Gerencia y RRHH):
  - quién está fuera hoy;
  - ranking mensual de ausencias y tardanzas;
  - horas extra por departamento;
  - saldos altos y negativos;
  - solicitudes que llevan más de 48 horas sin respuesta.
- **Auditoría** (RRHH y Admin):
  - cada acción importante con su valor anterior y el nuevo;
  - filtros por persona, tipo de evento y fechas;
  - nadie puede editarla ni borrarla, porque la base de datos lo impide con triggers;
  - RRHH no ve los eventos del Admin.

## Arquitectura

![Diagrama de arquitectura de alto nivel de Gestio Libre](docs/arquitectura.png)

| Capa | Tecnología |
|---|---|
| Web | **Flutter web**, servida por nginx |
| API | **Rust**: Axum + SQLx + Tokio, en capas rutas → servicio → repositorio, con las reglas de negocio en módulos puros |
| Base de datos | **MariaDB 11.4**, con 7 migraciones versionadas ([modelo de datos](docs/modelo-de-datos.md)) |
| Producción | Máquina virtual Ubuntu en **Azure**. Caddy da HTTPS (Let's Encrypt) y reparte entre la web y la API. Todo corre en Docker Compose |

```
navegador ──HTTPS──▶ Caddy ──▶ web (nginx)
                                 ├─ /       → archivos de Flutter web
                                 └─ /api/*  → api (Rust) ──▶ MariaDB
```

La web y la API comparten el mismo origen, así que no hay CORS. La cookie de sesión no es accesible desde
JavaScript.

## Documentación

| Documento | Qué tiene |
|---|---|
| [docs/AI-DEVELOPMENT-LOG.md](docs/AI-DEVELOPMENT-LOG.md) | Cómo se construyó con IA: agentes y sus roles, MCP, skills, cronología, métricas y lecciones |
| [docs/arquitectura.png](docs/arquitectura.png) | Diagrama de arquitectura de alto nivel |
| [docs/modelo-de-datos.md](docs/modelo-de-datos.md) | Diagramas de las 21 tablas y las reglas que cuida la base de datos |
| [docs/superpowers/specs/](docs/superpowers/specs/) | Especificaciones: objetivo, roles, reglas de negocio, arquitectura y pruebas ([diseño principal](docs/superpowers/specs/2026-11-26-gestio-libre-design.md)) |
| [docs/superpowers/plans/](docs/superpowers/plans/) | Plan de cada rebanada con sus tareas, más la [hoja de ruta](docs/superpowers/plans/2026-11-26-hoja-de-ruta.md) y los contratos de API |
| [QA/README.md](QA/README.md) | Pruebas de punta a punta con Playwright |

El backlog está en los **issues** de GitHub: una issue por rebanada. El historial de cambios está en los **pull
requests** #11–#35: uno por rebanada o ajuste, cada uno con su descripción y su verificación.

## Pruebas

| Tipo | Cantidad (al 12-dic-2026) | Dónde |
|---|---|---|
| Unitarias e integración de la API (contra MariaDB real) | ~640 | `api/src/**` y `api/tests/` |
| Widgets y lógica de Flutter | 435 | `app/test/` |
| De punta a punta (Playwright) | 134 | `QA/pruebas/01–14` |

Además: `cargo clippy -D warnings`, `cargo deny` sobre las dependencias y `flutter analyze`.

## Requisitos (Windows)

- Git
- Docker Desktop

No hace falta instalar Rust ni Flutter: los dos corren dentro de Docker.

## Correr en local

1. Copiar `.env.example` a `.env` y completarlo (`.env` nunca se sube al repositorio).
2. Levantar todo (la primera vez tarda varios minutos, porque compila Flutter dentro de Docker):

       docker compose up -d --build

3. Abrir http://localhost:8080 y entrar con el admin inicial definido en `.env`.

### Comandos de prueba

| Qué | Comando |
|---|---|
| Pruebas de la API | `docker compose run --rm rust cargo test` |
| Clippy | `docker compose run --rm rust sh -c "rustup component add clippy && cargo clippy --all-targets -- -D warnings"` |
| Pruebas y análisis de Flutter | `docker compose run --rm flutter sh -c "flutter pub get && flutter test && flutter analyze"` |
| Punta a punta | `.\QA\correr.ps1` (agrega `-Ver` para mirar el navegador) |

Las pruebas de Rust y Flutter corren en Docker porque Smart App Control de Windows bloquea los ejecutables de
prueba compilados fuera de él.

**cargo-deny:** la primera vez se instala en el volumen persistente.

    docker compose run --rm rust sh -c "cargo install --locked --root /target/herramientas cargo-deny"
    docker compose run --rm rust sh -c "apt-get update -qq && apt-get install -y -qq git ca-certificates && /target/herramientas/bin/cargo-deny check"

Dos avisos (RUSTSEC-2023-0071 de `rsa` y RUSTSEC-2026-0543 de `chrono`) se ignoran a propósito. Las razones están
en `api/deny.toml`.

## Despliegue

`.\infra\produccion\desplegar.ps1` hace todo el despliegue:
1. compila las imágenes en la PC;
2. las manda al servidor por SSH;
3. reinicia solo los contenedores que cambiaron;
4. crea la etiqueta `despliegue-AAAA-MM-DD-HHMM` con la versión publicada.

El script solo despliega desde `main` limpio y al día con GitHub. Las contraseñas de producción viven solo en el
`.env` del servidor. Los archivos de producción (Compose, Caddyfile, nginx) están en
[infra/produccion/](infra/produccion/).

## Recorrido manual

Este recorrido parte de una base de datos vacía. Usa una ventana privada distinta para cada persona.

Detrás de Docker todas las ventanas comparten una sola IP, y el login admite 10 intentos por minuto por IP. Si ves
"demasiados intentos", espera un minuto.

1. Levanta todo.
2. El admin inicial entra y cambia su contraseña. Aunque falle su contraseña muchas veces, el Admin nunca queda bloqueado.
3. Crea un colaborador.
4. El colaborador entra en otra ventana privada y cambia su contraseña.
5. Falla 5 veces y queda bloqueado.
6. El admin lo desbloquea y el colaborador vuelve a entrar.
7. El admin crea una persona de Recursos Humanos, que entra en una tercera ventana y cambia su contraseña. En
   *Usuarios* gestiona a los demás, pero no ve al Admin ni tiene botones en su propia fila.
8. RRHH le asigna una contraseña temporal al colaborador (*Contraseña temporal* en su fila). Recarga la ventana del
   colaborador: vuelve al login y, al entrar con la temporal, debe cambiarla.
9. El admin desactiva al colaborador y su sesión se cierra.
10. El Admin entra a *Reportes* → *Auditoría* y filtra por persona o por tipo: ahí aparecen todas esas acciones.

## Estructura del repositorio

| Carpeta | Qué hay |
|---|---|
| `api/` | API en Rust: `src/` por módulo (usuarios, solicitudes, planilla…), `migrations/` y `tests/` |
| `app/` | Web en Flutter: `lib/` por pantalla y `test/` |
| `QA/` | Pruebas de punta a punta con Playwright y TypeScript |
| `infra/` | Dockerfile de Flutter, nginx y los archivos de producción |
| `docs/` | Especificaciones, planes, modelo de datos y AI Development Log |
| `.github/workflows/` | Revisión automática de conflictos en cada PR |
