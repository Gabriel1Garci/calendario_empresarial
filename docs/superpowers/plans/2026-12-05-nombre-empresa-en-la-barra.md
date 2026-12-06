# Nombre de la empresa en la barra — Plan de implementación

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** La barra superior, la pantalla de inicio de sesión y la pestaña del navegador muestran el nombre de la empresa que RRHH guarda en Catálogos → Parámetros de planilla.

**Architecture:** Un pedido público `GET /api/empresa` devuelve solo el nombre (lo lee de los parámetros de planilla). En la web, un `FutureProvider` lo carga una vez; la barra, el login y `MaterialApp.title` lo leen, con respaldo `Gestio Libre`; al guardar los parámetros se invalida el proveedor.

**Tech Stack:** Rust/Axum + SQLx + MariaDB; Flutter web (Riverpod); Playwright (QA/).

**Spec:** docs/superpowers/specs/2026-12-05-nombre-empresa-en-la-barra-design.md

## Global Constraints

- Contrato: `GET /api/empresa` → `200` con cuerpo exacto `{"nombre": "<texto>"}` (solo esa clave), **sin sesión**; el texto es `empresa_nombre` de los parámetros de planilla recortado de espacios (puede ser `""`). Sin RUC ni otros parámetros.
- Texto de respaldo exacto: `Gestio Libre` (si el pedido falla, la respuesta no es el JSON esperado o el nombre llega vacío).
- Valor de fábrica de `empresa_nombre`: `Gestio Libre S.A.` (ya existe; no cambia).
- El logo (`LogoGestio`) no cambia. En pantallas angostas la barra sigue mostrando solo el logo.
- Identificadores en español; cada archivo nuevo nombra su patrón en la cabecera (estilo del repo).
- Pruebas solo en Docker: `docker compose run --rm rust cargo test`, clippy con `-D warnings`, `docker compose run --rm flutter sh -c "flutter pub get && flutter test && flutter analyze"`. En worktrees sin `.env`, anteponer `MARIADB_ROOT_PASSWORD=x MARIADB_PASSWORD=x`.

## Review Focus

- Nombre muy largo (80 caracteres) en la barra a 1280 px: se corta con "…", sin desbordar ni empujar el menú fuera de la pantalla.
- La API sin sesión y con una cookie vencida: el pedido sigue respondiendo 200 (no 401) y la web no dispara "sesión vencida".
- Respuesta inesperada (lista, 500, sin red): la web muestra `Gestio Libre` y no lanza errores.
- RRHH guarda un nombre nuevo: la barra cambia sin recargar la página.
- La prueba QA que cambia el nombre lo devuelve a su valor al final aunque falle (otras pruebas leen el recibo).

---

### Task 1: API — `GET /api/empresa`

**Files:**
- Modify: `api/src/catalogos/rutas.rs` (ruta y handler sin `UsuarioActual`)
- Modify: `api/src/catalogos/servicio.rs` (función `leer_datos_empresa`)
- Modify: `api/src/catalogos/modelo.rs` (struct `DatosEmpresa { nombre: String }`, `Serialize`)
- Test: `api/tests/catalogos.rs`

**Interfaces:**
- Produces: `GET /api/empresa` → `{"nombre": String}` (contrato de Global Constraints).

- [ ] **Step 1: Pruebas que fallan** en `api/tests/catalogos.rs`:
  - `empresa_sin_sesion_da_nombre_de_fabrica`: GET sin cookie → 200, cuerpo == `{"nombre":"Gestio Libre S.A."}` (comparar el JSON completo, así se prueba que no hay más claves).
  - `empresa_da_el_nombre_que_guarda_rrhh`: RRHH lee `/api/catalogos/planilla`, cambia `empresa_nombre` a `"  Comercial Istmo S.A.  "` y hace PUT; luego GET `/api/empresa` sin cookie → `{"nombre":"Comercial Istmo S.A."}`.
  - `empresa_con_cookie_vencida_responde_igual`: GET con una cookie de sesión inválida → 200 (no 401).
- [ ] **Step 2:** `docker compose run --rm rust cargo test --test catalogos empresa` → FALLAN (404).
- [ ] **Step 3:** Implementar. `servicio::leer_datos_empresa(estado) -> Result<DatosEmpresa, ErrorApi>` usa `planilla_repo::leer_configuracion` y recorta con `trim()`. El handler no pide `UsuarioActual`. Revisar que el middleware CSRF y el de sesión no bloqueen un GET sin cookie (si la cookie inválida provoca 401 en algún extractor global, el handler no debe usar ese extractor).
- [ ] **Step 4:** `cargo test` completo y clippy → verdes.
- [ ] **Step 5:** Commit `feat(api): GET /api/empresa con el nombre de la empresa (público)`.

### Task 2: Web — nombre en barra, login y pestaña

**Files:**
- Create: `app/lib/empresa/nombre_empresa.dart` (`nombreEmpresaDeRespaldo = 'Gestio Libre'`, `final nombreEmpresaProvider = FutureProvider<String>`)
- Modify: `app/lib/navegacion/barra_superior.dart:169` (texto de la barra)
- Modify: `app/lib/auth/pantalla_login.dart:63` (texto debajo de `LogoGestio`)
- Modify: `app/lib/main.dart:27` (`title:` del `MaterialApp.router`)
- Modify: `app/lib/catalogos/formulario_parametros_planilla.dart:134` (`ref.invalidate(nombreEmpresaProvider)` tras guardar con éxito)
- Test: `app/test/empresa/nombre_empresa_test.dart`, `app/test/navegacion/barra_superior_test.dart`, `app/test/auth/pantalla_login_test.dart`, `app/test/catalogos/pantalla_catalogos_test.dart`

**Interfaces:**
- Consumes: `GET /api/empresa` (contrato). Ruta en el cliente: `/empresa` (el `ClienteApi` antepone `/api`, como `'/catalogos/planilla'`).
- Produces: `nombreEmpresaProvider` (`FutureProvider<String>`) que **nunca** queda en error: ante cualquier fallo o nombre vacío devuelve `nombreEmpresaDeRespaldo`.

- [ ] **Step 1: Pruebas que fallan:**
  - `nombre_empresa_test.dart`: con MockClient `/api/empresa` → `{"nombre":"Comercial Istmo S.A."}` el proveedor da `"Comercial Istmo S.A."`; con `{"nombre":"  "}`, con 500, con `[]` y con excepción de red da `"Gestio Libre"`.
  - Barra: con sesión RRHH a 1280 px y `/api/empresa` → `Comercial Istmo S.A.`, `find.text('Comercial Istmo S.A.')` aparece y `find.text('Gestio Libre')` no; con un nombre de 80 caracteres no hay excepción de desborde (`tester.takeException()` es null) y el `Text` usa `TextOverflow.ellipsis`.
  - Login: muestra el nombre de `/api/empresa` debajo del logo.
  - Pestaña: `tester.widget<MaterialApp>(find.byType(MaterialApp)).title == 'Comercial Istmo S.A.'`.
  - Catálogos: tras guardar los parámetros con éxito, `/api/empresa` se pide de nuevo (contar pedidos en el MockClient).
- [ ] **Step 2:** `flutter test` de esos archivos → FALLAN.
- [ ] **Step 3:** Implementar. Las pruebas existentes cuyo MockClient responde `[]` a rutas desconocidas deben seguir viendo `Gestio Libre` (respaldo). En la barra, el texto va dentro de un `Flexible` con `maxLines: 1` y `overflow: TextOverflow.ellipsis`, sin quitar espacio al menú desplazable.
- [ ] **Step 4:** `flutter test` completo + `flutter analyze` → verdes.
- [ ] **Step 5:** Commit `feat(app): nombre de la empresa en la barra, el login y la pestaña`.

### Task 3: QA — `14-nombre-empresa.spec.ts`

**Files:**
- Create: `QA/pruebas/14-nombre-empresa.spec.ts`
- Modify: `QA/README.md` (fila de la spec 14), `QA/ayudas/pantallas.ts` solo si hace falta una ayuda nueva

**Interfaces:**
- Consumes: Task 1 y Task 2 (textos: el nombre sale tal cual en la barra, debajo del logo en el login y en `document.title`).

- [ ] **Step 1:** Escribir la spec: RRHH entra, va a Catálogos → Parámetros de planilla, guarda *Nombre de la empresa* = `Comercial Istmo S.A.`; sin recargar, la barra muestra `Comercial Istmo S.A.` y `page.title()` es `Comercial Istmo S.A.`; cierra sesión y la pantalla de inicio muestra `Comercial Istmo S.A.`; `GET /api/empresa` sin cookie (`request` de Playwright) da `{"nombre":"Comercial Istmo S.A."}`. Al final (en `finally`/`afterAll`) devuelve el nombre que había antes.
- [ ] **Step 2:** Tras unir Task 1 y 2: `powershell -NoProfile -ExecutionPolicy Bypass -File QA\correr.ps1 -Pruebas 14` → pasa; luego 01–14 completo → todo verde.
- [ ] **Step 3:** Commit `test(qa): nombre de la empresa en barra, login y pestaña`.
