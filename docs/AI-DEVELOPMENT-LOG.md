# AI Development Log — Gestio Libre

Registro de cómo se construyó Gestio Libre con IA generativa y multiagentes, del 26 de noviembre al 13 de
diciembre de 2026, para el Proyecto Final de Tópicos Especiales II (U.T.P. — F.I.S.C., 1GS-242).

**Pregunta del curso:** ¿cómo usar IA con multiagentes para acelerar el ciclo completo de desarrollo sin
sacrificar calidad?

**Respuesta de este proyecto:**
- **Acelerar:** cada parte del trabajo la hace un agente distinto, y las partes independientes (API, web y
  pruebas) avanzan al mismo tiempo.
- **Sin perder calidad:**
  - nada se escribe sin una especificación aprobada por el humano;
  - todo se escribe con pruebas primero;
  - cada tarea la revisa otro agente distinto del que la escribió;
  - el humano revisa y fusiona cada PR.

---

## 1. Herramientas

| Qué | Cuál | Para qué |
|---|---|---|
| Agente | **Claude Code** (extensión de VS Code y terminal) | Orquestar, programar, probar, hacer commits y PRs |
| Modelos (en la nube, Anthropic, EE. UU.) | **Claude Opus 5.5**, **Claude Sonnet 5.5**, **Claude Haiku 5.5** | Un modelo por rol (sección 2) |
| MCP | **Stitch** (Google) | Leer y generar las pantallas del prototipo web (178 llamadas) |
| MCP | **Playwright** (modo visión) | Que Gabriel vea el navegador mientras corren las pruebas de punta a punta |
| Skills | **Superpowers**: `brainstorming`, `writing-plans`, `subagent-driven-development`, `systematic-debugging`, `verification-before-completion`, `finishing-a-development-branch` | Proceso: diseñar → planear → ejecutar con subagentes → verificar → cerrar la rama |
| Skill | **memory-bank** | Banco de memoria del proyecto para no releer todo el código en cada sesión |
| Markdowns | `docs/superpowers/specs/` (diseños), `docs/superpowers/plans/` (planes por tarea), banco de memoria, memorias persistentes del agente | El contexto que comparten todos los agentes |
| Integración | **GitHub** (issues, ramas, PRs, Actions) y **Azure** (servidor) | Backlog, revisión, CI y despliegue |

**Esquema de trabajo:** IA en la nube. El código, las pruebas y la base de datos corren en local, en Docker.

## 2. Roles: el humano dirige y los agentes ejecutan

| Rol | Quién | Qué hace |
|---|---|---|
| **Director del proyecto** | **Gabriel (humano)** | Define el problema y los requisitos, decide cada regla de negocio, aprueba el diseño y los planes, revisa el código, fusiona los PRs y configura el servidor de Azure |
| **Orquestador** | Claude Opus 5.5 | Hace las preguntas del descubrimiento, escribe el diseño y los planes, reparte las tareas, revisa las pruebas y los cambios de código, abre los PRs y mantiene la memoria |
| **Implementadores** | Claude Sonnet 5.5 (132 subagentes) | Escriben el código, las pruebas unitarias y las de integración, con pruebas primero |
| **Revisores** | Claude Opus 5.5 (27 subagentes) | Revisan cada tarea contra el plan y la especificación, y hacen la revisión final de la rama |
| **Exploradores** | Claude Haiku 5.5 (9 subagentes) | Leen y buscan en el código; no escriben |
| **Diseñador de UI** | Stitch (vía MCP) | Prototipo web: el orquestador lee sus pantallas antes de construir cada interfaz |

**Una regla que se aprendió en el camino:** el 29 de noviembre, Opus programó directamente una corrección.
Gabriel lo corrigió, y desde entonces Opus no escribe código del aplicativo: lo hace Sonnet, y Opus revisa la
evidencia y los cambios.

### Trabajo en paralelo (desde la rebanada 6)

Para avanzar más rápido, Gabriel pidió trabajar en varias **líneas paralelas**, cada una en su propio
`git worktree`:

```mermaid
flowchart LR
    G([Gabriel<br/>director]) -->|requisitos y aprobación| O[Opus<br/>orquestador]
    O -->|contrato de API fijo| C[(Contrato<br/>rutas, JSON, errores)]
    C --> A[Sonnet<br/>línea API<br/>Rust]
    C --> W[Sonnet<br/>línea Web<br/>Flutter]
    C --> Q[Sonnet<br/>línea QA<br/>Playwright]
    A --> R[Opus<br/>revisor]
    W --> R
    Q --> R
    R -->|hallazgos| A
    R -->|hallazgos| W
    R -->|hallazgos| Q
    R --> P[Pull request<br/>Closes #N]
    P -->|revisa y fusiona| G
    S[Stitch MCP] -.->|pantallas| W
    H[Haiku<br/>explorador] -.->|lectura| O
```

La clave es el **contrato primero**: antes de lanzar las líneas, el orquestador fija las rutas, el JSON, los
errores y los textos de la interfaz. Así la web y las pruebas se construyen contra la API sin esperarla. Lo que
comparten todas las líneas (menú, plan, issue) lo toca solo el orquestador.

## 3. El ciclo de cada rebanada (Spec-Driven Development)

El proyecto se dividió en **rebanadas verticales**: cada una lleva base de datos, API, pantalla y pruebas, y deja
algo que se puede demostrar. Cada rebanada siguió el mismo ciclo:

| Paso | Quién | Artefacto |
|---|---|---|
| 1. Descubrimiento y requisitos | Gabriel + Opus (skill `brainstorming`, una pregunta a la vez) | Decisiones marcadas **[Decidido]** (Gabriel) o **[Propuesta]** (IA) |
| 2. Diseño | Opus escribe; Gabriel aprueba | `docs/superpowers/specs/*-design.md` |
| 3. Backlog | Opus | Issue de GitHub por rebanada (#1–#9) |
| 4. UX/UI | Stitch (MCP) + Opus | Pantallas de referencia del prototipo |
| 5. Plan | Opus (skill `writing-plans`) | `docs/superpowers/plans/*.md`, con tareas pequeñas y casillas |
| 6. Desarrollo | Sonnet (skill `subagent-driven-development`), pruebas primero | Código + pruebas en una rama o worktree |
| 7. Revisión de código | Opus revisor por tarea + revisión final de la rama | Correcciones antes del PR |
| 8. Pruebas de punta a punta | Sonnet en la línea QA | `QA/pruebas/NN-*.spec.ts` (se conservan) |
| 9. Verificación | Opus (skill `verification-before-completion`) | Salida real de `cargo test`, `flutter test` y QA antes de decir "listo" |
| 10. PR | Opus abre; **Gabriel revisa y fusiona** | PR con `Closes #N` |
| 11. Despliegue | Gabriel en el servidor, guiado paso a paso; script `desplegar.ps1` | App en Azure con HTTPS |
| 12. Feedback y mejoras | Gabriel prueba y pide ajustes | PRs de ajustes (#27, #30, #35) |
| 13. Memoria | Opus | Banco de memoria actualizado al cerrar cada tarea |

## 4. Cronología

| Fecha | Qué pasó | PRs |
|---|---|---|
| 26 nov | Se perdió el progreso anterior y el proyecto **reinició desde cero**. Descubrimiento con Gabriel, diseño aprobado, hoja de ruta y 9 issues. Rebanada 0 (login, usuarios, auditoría, web y QA) con 20 subagentes Sonnet y 4 revisores Opus | #11 |
| 27 nov | Cálculo puro de horas extra y de planilla en ramas paralelas; paginación de usuarios | #12, #13, #14 |
| 28 nov | Rebanada 1 (organización) y rebanada 2 (solicitudes y cupos, con la carrera de dos aprobaciones sobre el último cupo) | #15, #16 |
| 29 nov | Se crea el **banco de memoria**. Rebanada 3 (saldo), gestión de usuarios por RRHH y rebanada 4 (calendario, guiada por Stitch) | #17, #18, #19 |
| 30 nov | Rebanada 5: ausencias, tardanzas y horas extra | #20 |
| 4 dic | Rebanada 6 (planilla, XIII mes, recibos PDF) en **tres líneas paralelas** (API, Web y QA) con contrato de API fijo. Gabriel agrega un agente revisor de PR en GitHub Actions (PR Guardian) | #21–#25 |
| 5 dic | Rebanada 7 (panel de Gerencia y auditoría) en tres líneas paralelas; ajustes pedidos por Gabriel | #26, #27 |
| 10 dic | Imagen Docker del front para el despliegue | #28, #29 |
| 12 dic | Nombre de la empresa en la interfaz; se arregla y luego se quita el revisor con IA del PR; **despliegue en Azure** (Gabriel configura el servidor él mismo, guiado paso a paso); distribución a pantalla completa | #30–#35 |
| 13 dic | Revisión de la entrega contra la guía del profesor; modelo de datos, README y este log | — |

## 5. Métricas

| Métrica | Valor |
|---|---|
| Días de trabajo | 18 (26 nov – 13 dic) |
| Sesiones del orquestador | 16 |
| Subagentes lanzados | **169**: 132 Sonnet, 27 Opus, 9 Haiku y 1 de lectura web |
| Llamadas al MCP de Stitch | 178 |
| Skills distintas usadas | 7 |
| Commits | 78: **57 con la marca de co-autoría de Claude**; los otros 21 son de Gabriel o fusiones con *squash* (sección 6) |
| Pull requests | 25 (#11–#35), todos fusionados por Gabriel |
| Issues | 9 (rebanadas 0–8) |
| Pruebas automatizadas | ~640 en Rust (unitarias e integración contra MariaDB), 435 en Flutter y 134 de punta a punta con Playwright |
| Migraciones de base de datos | 7 (21 tablas, ver [modelo-de-datos.md](modelo-de-datos.md)) |

Las métricas de agentes salen de los registros de sesión de Claude Code. Las de git, de `git log` y de GitHub.

## 6. Cómo distinguir el trabajo humano del de los agentes

- **Commits:** los que escribió un agente terminan con `Co-Authored-By: Claude …`. Los de Gabriel no lo llevan:
  configuración inicial, workflow de revisión de PR, guía del agente PR Guardian y fusiones. Algunos PRs se fusionaron
  con *squash* y GitHub no conservó la marca (#28, #32–#34). En esos casos, la marca del PR (punto siguiente) dice
  quién lo escribió.
- **Pull requests:** los que preparó el agente terminan con `🤖 Generated with Claude Code` (17 de 25). Los 25 los
  revisó y fusionó Gabriel.
- **Decisiones:** en el diseño, **[Decidido]** = lo decidió Gabriel; **[Propuesta]** = lo propuso la IA y Gabriel lo
  aceptó.
- **Servidor:** el servidor de Azure lo configuró Gabriel con sus propias manos. El agente solo explicaba cada paso.

## 7. Cómo se cuidó la calidad

- **Anti-objetivos escritos antes de programar**, por ejemplo: "que una regla se valide solo en la pantalla y se
  pueda saltar llamando a la API" o "que una cifra de la planilla no se pueda rastrear".
- **Reglas de negocio en funciones puras de Rust** (cupos, saldo, planilla, estados), probadas sin base de datos.
- **Pruebas primero** y casos de planilla calculados a mano.
- **Pruebas de integración contra MariaDB real**, incluida la carrera de dos aprobaciones simultáneas.
- **Un revisor distinto del autor** en cada tarea, más la revisión final de la rama.
- **Verificar antes de afirmar:** ningún "listo" sin la salida real de las pruebas.
- **Seguridad:**
  - OWASP ASVS nivel 2 como guía;
  - cookies de sesión, CSRF, límite de intentos de login y auditoría inmutable;
  - `cargo deny` sobre las dependencias;
  - secretos solo en `.env`, que nunca se sube al repositorio.
- **Código legible para el humano:** nombres en español y patrones de diseño nombrados en cada archivo, porque
  Gabriel revisa el código.

## 8. Problemas y lecciones

| Problema | Qué se hizo | Lección |
|---|---|---|
| Se perdió el progreso de una versión anterior | Reinicio el 26 de noviembre, con todo el diseño en el repositorio y un banco de memoria | El contexto de los agentes debe vivir en archivos, no en la conversación |
| Releer todo el código en cada sesión gastaba contexto | Banco de memoria (skill `memory-bank`) con el mapa de módulos y el siguiente paso | Darles a los subagentes rutas exactas en vez de pedirles explorar |
| El orquestador programó directamente | Gabriel lo corrigió y los roles quedaron estrictos | El humano tiene que hacer cumplir el reparto de roles |
| Smart App Control de Windows bloqueaba los ejecutables de prueba | Todas las pruebas de Rust y Flutter corren en Docker | Un entorno reproducible también protege del sistema operativo |
| Las maquetas de Stitch tenían cifras y reglas inconsistentes | Regla: Stitch manda en lo visual, el diseño en la lógica | La IA de UI genera datos de ejemplo, no requisitos |
| Una prueba de carrera reveló un interbloqueo en MariaDB (*gap lock*) | Orden fijo de bloqueo: usuario → departamento → solicitudes | Las pruebas de concurrencia encuentran lo que la revisión no ve |
| El revisor de PR con IA (GitHub Models) fallaba y el servicio se retiró | Se arregló (#31) y luego se quitó (#32); el check quedó solo para conflictos | Una dependencia de IA externa también es un punto de falla del CI |
| Trabajar en paralelo sobre los mismos archivos produce conflictos | Contrato de API fijo y una carpeta por línea (`api/`, `app/`, `QA/`) | Paralelizar exige fijar primero las interfaces |

## 9. Temas del curso aplicados

| Tema | Dónde se aplicó |
|---|---|
| Lab3 — Desarrollo con editor con IA | Claude Code dentro de VS Code |
| Lab4 — Generar software con un *web builder* | Prototipo de pantallas en Stitch |
| Lab7 — MCP | Consumo de los MCP de Stitch y Playwright |
| Lab8 — Agentes de IA | Subagentes con un rol cada uno |
| Lab9 — Skills para agentes | Superpowers y memory-bank |
| Lab10 — Agente CLI | Claude Code en la terminal: commits, PRs, pruebas y despliegue |
| Lab12 — Agente en la nube | Agente revisor de PR en GitHub Actions (PR Guardian, #31) |
| Lab13 — Spec-Driven Development | Diseño → plan → tareas → código; contratos de API |
| Lab16 — Multiagentes, planificación, PR, CI/CD y MCP | Líneas paralelas, PRs con `Closes #N`, workflow de GitHub Actions y script de despliegue |
| Asig2 — Ingeniería de software vs. *vibe coding* | Especificación, pruebas y revisión antes de cada fusión |
| Asig6 — Antipatrones al usar IA | Anti-objetivos del diseño y las lecciones de la sección 8 |
