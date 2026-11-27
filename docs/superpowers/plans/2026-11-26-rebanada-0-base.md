# Rebanada 0 — Base: Plan de implementación

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Con `docker compose up` se levanta la app web; un Admin inicia sesión, cambia su contraseña inicial y crea, edita, desactiva y desbloquea usuarios. Todo queda en una auditoría que no se puede modificar.

**Architecture:** Tres contenedores: `mariadb`, `api` (Rust, Axum + SQLx) y `web` (nginx). nginx sirve la app Flutter web compilada y reenvía `/api/*` a la api, así que todo comparte el mismo origen. La sesión vive en la base de datos y viaja en una cookie `HttpOnly`. La lógica pura (contraseñas, política, bloqueo, tokens) va separada de HTTP y de SQL, para poder probarla con pruebas unitarias.

**Tech Stack:** Rust estable (MSVC en Windows), Axum 0.8, Tokio 1, SQLx 0.8 (MySQL/MariaDB, consultas en tiempo de ejecución con `.bind()`), argon2 0.5, chrono 0.4, serde 1, axum-extra 0.10 (cookies), tower-http 0.6. MariaDB 11.4. Flutter estable (web) con go_router, flutter_riverpod e http. nginx 1.27.

**Spec:** [docs/superpowers/specs/2026-11-26-gestio-libre-design.md](../specs/2026-11-26-gestio-libre-design.md) — §3, §5, §9, §10 y §6.8. Hoja de ruta: [2026-11-26-hoja-de-ruta.md](2026-11-26-hoja-de-ruta.md).

## Global Constraints

- **Código, nombres, mensajes y comentarios en español.** Identificadores sin tildes (`contrasena`, `sesion`, `auditoria`). Gabriel revisa todo el código para entender cómo funciona, así que los nombres tienen que explicar qué hace cada cosa (`buscar_por_correo`, no `find` ni `get_u`).
- **Patrones de diseño explícitos** (nombrados en el comentario de cabecera de cada archivo, ej.: `//! Patrón Repositorio: ...`):
  - **Capas por módulo (backend):** `rutas.rs` (controlador delgado: lee la petición, llama al servicio y arma la respuesta) → `servicio.rs` (**capa de servicio**: reglas de negocio y transacciones) → `repo.rs` (**patrón Repositorio**: solo SQL). Las rutas nunca escriben SQL y los repositorios nunca deciden reglas. Esto aplica a `auth/` y `usuarios/`: se agregan `api/src/auth/servicio.rs` y `api/src/usuarios/servicio.rs`, y las funciones de login, cambio de contraseña y gestión de usuarios descritas en las tareas viven en el servicio.
  - **DTO:** los structs que entran (`NuevoUsuario`, `CambiosUsuario`) y salen (`UsuarioPublico`) de la API van separados del modelo de base de datos (`Usuario`).
  - **Extractor / Middleware** (cadena de responsabilidad de Axum/tower) para sesión, CSRF y cambio obligatorio de contraseña.
  - **Inyección de dependencias** por `EstadoApp` (backend) y por *providers* de Riverpod (frontend), lo que permite reemplazar la API por un `MockClient` en las pruebas.
  - **Frontend:** separación pantalla (widget) → notifier/estado (Riverpod) → cliente de API (`*_api.dart`). Los widgets no hacen llamadas HTTP directamente.
  - Las rebanadas siguientes usarán además **máquina de estados** (transiciones de solicitudes) y **Estrategia** (cálculo de recargos y deducciones de planilla).
- **Comentarios:** cada archivo empieza con un comentario de 1 a 3 líneas que dice qué hace y qué patrón usa. Cada función pública lleva un comentario de documentación de una línea.
- **Dependencias mínimas y versiones fijadas:** en `Cargo.toml`, cada crate se fija con `=` a la versión exacta que se resuelva al agregarla (ej.: `axum = "=0.8.x"`). En `pubspec.yaml`, versión exacta sin `^`. No se agrega ningún crate o paquete que no esté en este plan sin justificarlo en el commit.
- `cargo deny check` sin hallazgos al cerrar la rebanada (incluye las alertas de seguridad de RustSec; no se usa `cargo-audit` porque Smart App Control de Windows bloquea su compilación). Sin npm.
- **Secretos solo en `.env`** (en `.gitignore`); `.env.example` sin valores reales.
- **SQL:** solo `sqlx::query(...)` / `query_as(...)` con `.bind()`. Prohibido `format!` para armar SQL. Sin macros `query!` (no requieren base de datos al compilar).
- **Fechas y horas:** columnas `DATETIME(3)` en **UTC**; columnas `DATE` en hora de Panamá (UTC−5 fija, sin horario de verano: `FixedOffset::west_opt(5 * 3600)`).
- **Errores de la API:** siempre JSON `{"error": "<codigo_snake_case>", "mensaje": "<texto en español para mostrar>"}`.
- **Correos:** se guardan y se comparan con `trim()` y en minúsculas.
- **Contraseñas:** Argon2id con parámetros por defecto del crate `argon2`; mínimo **10** caracteres.
- **Bloqueo:** **5** intentos fallidos seguidos → usuario bloqueado; solo el Admin desbloquea.
- **Sesión:** cookie `gl_sesion`, `HttpOnly`, `Secure`, `SameSite=Strict`, `Path=/`. Vence tras **8 horas** sin actividad.
- **CSRF:** toda petición `POST`/`PUT`/`PATCH`/`DELETE` a `/api` debe traer el encabezado `X-Gestio: 1`; sin él → 403 `csrf`.
- **Límite de login por IP:** máximo **10** intentos por minuto por IP → 429 `demasiados_intentos`. La IP sale de `X-Forwarded-For`, que pone nginx.
- **Roles** (valores exactos en la base de datos y en JSON): `colaborador`, `supervisor`, `rrhh`, `gerencia`, `admin`.
- **Rust se compila y prueba DENTRO de Docker** (Smart App Control de Windows bloquea las macros de Rust): todo comando `cargo …` de este plan se ejecuta como `docker compose run --rm rust cargo …` desde la raíz del repo (servicio `rust`, perfil `herramientas`; ya trae `DATABASE_URL` con root hacia `mariadb`). MariaDB debe estar arriba: `docker compose up -d mariadb`.
- **Ramas:** todo el trabajo en `rebanada-0-base`; un commit por tarea; al final, pull request a `main` que cierra la issue de la rebanada 0.

## Review Focus

1. **Correo con mayúsculas o espacios** (`" Ana@Empresa.com "`): se debe poder iniciar sesión igual que con `ana@empresa.com`, y no se deben poder crear dos usuarios con esas variantes. → Pruebas en Tarea 4 y Tarea 5.
2. **Dos intentos fallidos simultáneos:** el contador no puede perder incrementos (debe ser `UPDATE … SET intentos_fallidos = intentos_fallidos + 1`, atómico). → Prueba en Tarea 4.
3. **Usuario desactivado, o cuya contraseña cambió, con una sesión abierta:** su siguiente petición debe dar 401. Al cambiar la contraseña se cierran sus **otras** sesiones. → Pruebas en Tarea 5 y Tarea 6.
4. **El Admin se desactiva a sí mismo o se quita el rol:** se rechaza si deja la app sin ningún Admin activo (409 `ultimo_admin`). → Prueba en Tarea 5.
5. **Cédula o correo repetidos:** 409 `correo_duplicado` / `cedula_duplicada` con mensaje claro, nunca 500. → Prueba en Tarea 5.

---

## Estructura de archivos

```
docker-compose.yml               servicios mariadb, api, web
.env.example                     variables sin valores reales
deny.toml                        reglas de cargo deny
infra/nginx/default.conf         sirve app/build/web y reenvía /api → api:8000; encabezados de seguridad
api/
  Cargo.toml
  Dockerfile                     multi-etapa: compila con rust, corre en debian slim
  migrations/0001_base.sql       usuarios, sesiones, auditoría + triggers
  src/main.rs                    arranque: config, pool, migraciones, admin inicial, servidor
  src/lib.rs                     expone módulos para las pruebas de integración
  src/config.rs                  Config::desde_entorno()
  src/estado.rs                  EstadoApp (pool, limitador)
  src/app.rs                     construir_app(estado) -> Router
  src/error.rs                   ErrorApi + IntoResponse
  src/roles.rs                   enum Rol
  src/auditoria.rs               registrar(...)
  src/auth/mod.rs
  src/auth/contrasena.rs         hash, verificación, política
  src/auth/token.rs              generar token, hash del token
  src/auth/limitador.rs          límite por IP en memoria
  src/auth/sesion.rs             crear, validar, cerrar; extractor UsuarioActual
  src/auth/middleware.rs         csrf, debe_cambiar_contrasena
  src/auth/servicio.rs           capa de servicio: login, logout, cambio de contraseña, admin inicial
  src/auth/rutas.rs              /api/auth/* (controladores delgados)
  src/usuarios/mod.rs
  src/usuarios/modelo.rs         Usuario, NuevoUsuario, CambiosUsuario, UsuarioPublico
  src/usuarios/repo.rs           Repositorio: SQL de usuarios
  src/usuarios/servicio.rs       capa de servicio: validaciones, duplicados, último admin, auditoría
  src/usuarios/rutas.rs          /api/usuarios/* (solo Admin, controladores delgados)
  tests/comun/mod.rs             helpers: app de prueba, login, petición con cookie
  tests/salud.rs
  tests/auditoria.rs
  tests/auth.rs
  tests/usuarios.rs
app/                             proyecto Flutter (solo web)
  pubspec.yaml
  assets/fuentes/                PlusJakartaSans (variable, OFL) — empaquetada, sin Google Fonts en tiempo de ejecución
  lib/main.dart
  lib/tema/tema.dart             colores y tipografía de Stitch
  lib/api/cliente_api.dart       ClienteApi: base /api, X-Gestio, ErrorApi
  lib/auth/sesion.dart           modelo UsuarioSesion + SesionNotifier (Riverpod)
  lib/auth/pantalla_login.dart
  lib/auth/pantalla_cambiar_contrasena.dart
  lib/navegacion/rutas.dart      go_router con redirecciones por sesión y rol
  lib/navegacion/barra_superior.dart  menú según el rol
  lib/inicio/pantalla_inicio.dart     bienvenida por rol (las rebanadas siguientes la llenan)
  lib/usuarios/usuarios_api.dart
  lib/usuarios/pantalla_usuarios.dart
  lib/usuarios/formulario_usuario.dart
  test/auth/pantalla_login_test.dart
  test/navegacion/rutas_test.dart
  test/usuarios/pantalla_usuarios_test.dart
```

---

### Task 0: Preparar el entorno de desarrollo (lo hace Gabriel)

**Files:** ninguno.

- [ ] **Step 1: Instalar** Git, Docker Desktop, Visual Studio Build Tools con "Desarrollo de escritorio con C++", Rust con `rustup` (toolchain `stable-x86_64-pc-windows-msvc`), Flutter SDK estable (agregar `flutter\bin` al PATH), Chrome, y luego `cargo install --locked cargo-deny`.
- [ ] **Step 2: Verificar** en una terminal nueva:

Run: `rustc --version; cargo --version; cargo deny --version; flutter --version; docker --version; docker compose version; flutter doctor`
Expected: cada comando imprime su versión; `flutter doctor` muestra ✓ en Flutter y Chrome (Android y Visual Studio para Windows pueden quedar en ✗: no se usan).

- [ ] **Step 3: Rama:** la rama `rebanada-0-base` ya existe (se creó con el commit de la planificación). Run: `git checkout rebanada-0-base`.

---

### Task 1: Esqueleto de la API, MariaDB y docker compose

**Files:**
- Create: `docker-compose.yml`, `.env.example`, `api/Cargo.toml`, `api/Dockerfile`, `api/src/{main,lib,config,estado,app,error}.rs`
- Test: `api/tests/salud.rs`, `api/tests/comun/mod.rs`

**Interfaces:**
- Produces:
  - `pub struct Config { pub url_base_datos: String, pub puerto: u16, pub admin_inicial_correo: Option<String>, pub admin_inicial_contrasena: Option<String>, pub cookie_segura: bool }` y `Config::desde_entorno() -> anyhow::Result<Config>`. Variables: `DATABASE_URL`, `PUERTO_API` (8000 por defecto), `ADMIN_INICIAL_CORREO`, `ADMIN_INICIAL_CONTRASENA`, `COOKIE_SEGURA` (`true` por defecto; `false` solo para pruebas locales por http).
  - `#[derive(Clone)] pub struct EstadoApp { pub pool: sqlx::MySqlPool, pub cookie_segura: bool }`. La Tarea 4 le agrega `pub limitador: Arc<Limitador>`.
  - `pub fn construir_app(estado: EstadoApp) -> axum::Router` en `app.rs`, con `GET /api/salud` → 200 `{"estado":"ok"}`.
  - `pub enum ErrorApi` con, como mínimo, las variantes `NoAutenticado` (401 `no_autenticado`), `Prohibido` (403 `prohibido`), `NoEncontrado` (404 `no_encontrado`), `Conflicto { codigo: &'static str, mensaje: String }` (409), `Validacion { codigo: &'static str, mensaje: String }` (400), `Bloqueado` (423 `usuario_bloqueado`), `DemasiadosIntentos` (429), `Interno(anyhow::Error)` (500 `interno`, **sin** detalles en la respuesta; el detalle va al log con `tracing`). Implementa `IntoResponse` con el JSON de Global Constraints.
  - `tests/comun/mod.rs`: `pub async fn app_de_prueba(pool: MySqlPool) -> Router` y `pub async fn pedir(app: &Router, metodo: &str, ruta: &str, cookie: Option<&str>, cuerpo: Option<serde_json::Value>) -> (StatusCode, HeaderMap, serde_json::Value)`. Agrega `X-Gestio: 1` en los métodos que modifican datos y `X-Forwarded-For: 10.0.0.1` siempre. Variante `pedir_desde(app, ip: &str, metodo, ruta, cookie, cuerpo)` para elegir la IP.

- [ ] **Step 1: `docker-compose.yml` y `.env.example`.** Servicio `mariadb` con imagen `mariadb:11.4`, volumen con nombre `datos_mariadb`, puerto `127.0.0.1:3306:3306` (solo local), variables `MARIADB_ROOT_PASSWORD`, `MARIADB_DATABASE=gestio`, `MARIADB_USER=gestio_app`, `MARIADB_PASSWORD`, `TZ=UTC`, y `healthcheck` con `healthcheck.sh --connect --innodb_initialized`. Servicio `api` (build `./api`) que depende de que `mariadb` esté sano, con `DATABASE_URL=mysql://gestio_app:${MARIADB_PASSWORD}@mariadb:3306/gestio`, sin puertos publicados hacia afuera. El servicio `web` se agrega en la Tarea 7. `.env.example` lista todas las variables con valores `cambiar_esto`.

- [ ] **Step 2: Escribir la prueba que falla** en `api/tests/salud.rs`:

```rust
#[sqlx::test]
async fn salud_responde_ok(pool: MySqlPool) {
    let app = comun::app_de_prueba(pool).await;
    let (estado, _, cuerpo) = comun::pedir(&app, "GET", "/api/salud", None, None).await;
    assert_eq!(estado, StatusCode::OK);
    assert_eq!(cuerpo, serde_json::json!({"estado": "ok"}));
}
```

Las pruebas usan `#[sqlx::test]`, que crea una base de datos temporal por prueba. Requiere `DATABASE_URL` con un usuario que pueda crear bases de datos: `mysql://root:<MARIADB_ROOT_PASSWORD>@127.0.0.1:3306/gestio`.

- [ ] **Step 3: Ejecutar y ver que falla**

Run: `docker compose up -d mariadb; cd api; cargo test --test salud`
Expected: FAIL (no compila: `construir_app` no existe).

- [ ] **Step 4: Implementar** `Cargo.toml` (dependencias: axum, tokio con `full`, sqlx con `runtime-tokio`, `tls-rustls`, `mysql`, `chrono`, `rust_decimal`, `migrate` y `macros`; serde, serde_json, anyhow, thiserror, tracing, tracing-subscriber, chrono; dev: tower con `util`, http-body-util), `config.rs`, `estado.rs`, `error.rs`, `app.rs`, `lib.rs` y `main.rs` (lee la config, crea el pool, corre `sqlx::migrate!("./migrations")`, escucha en `0.0.0.0:PUERTO_API`). `Dockerfile` multi-etapa: etapa `rust:<versión estable>-slim-bookworm` que compila en release; etapa final `debian:bookworm-slim` con `ca-certificates`, usuario sin privilegios, solo el binario y `migrations/`.

- [ ] **Step 5: Ejecutar y ver que pasa**

Run: `cargo test --test salud`
Expected: PASS. Además, `docker compose up -d --build api` y `docker compose ps` muestran `api` corriendo.

- [ ] **Step 6: Commit**

```bash
git add docker-compose.yml .env.example api/
git commit -m "feat(base): esqueleto de la api, mariadb y docker compose"
```

---

### Task 2: Migración base y auditoría inmutable

**Files:**
- Create: `api/migrations/0001_base.sql`, `api/src/auditoria.rs`, `api/src/roles.rs`
- Test: `api/tests/auditoria.rs`

**Interfaces:**
- Produces:
  - Tabla `usuarios`: `id BIGINT UNSIGNED AUTO_INCREMENT PK`, `nombre VARCHAR(80)`, `apellido VARCHAR(80)`, `cedula VARCHAR(20) UNIQUE`, `correo VARCHAR(160) UNIQUE`, `rol ENUM('colaborador','supervisor','rrhh','gerencia','admin')`, `departamento_id BIGINT UNSIGNED NULL` (sin FK todavía: la agrega la rebanada 1), `fecha_ingreso DATE NULL`, `salario_mensual DECIMAL(12,2) NULL`, `hash_contrasena VARCHAR(255)`, `debe_cambiar_contrasena BOOL NOT NULL DEFAULT TRUE`, `intentos_fallidos INT NOT NULL DEFAULT 0`, `bloqueado BOOL NOT NULL DEFAULT FALSE`, `activo BOOL NOT NULL DEFAULT TRUE`, `creado_en DATETIME(3)`, `actualizado_en DATETIME(3)`.
  - Tabla `sesiones`: `hash_token CHAR(64) PK`, `usuario_id` FK, `creada_en DATETIME(3)`, `ultima_actividad DATETIME(3)`, índice por `usuario_id`.
  - Tabla `auditoria`: `id BIGINT UNSIGNED AUTO_INCREMENT PK`, `usuario_id BIGINT UNSIGNED NULL` (quién; NULL = sistema o login fallido de un correo inexistente), `en_nombre_de BIGINT UNSIGNED NULL`, `accion VARCHAR(64)`, `entidad VARCHAR(64)`, `entidad_id VARCHAR(64) NULL`, `valor_anterior JSON NULL`, `valor_nuevo JSON NULL`, `ip VARCHAR(45) NULL`, `creado_en DATETIME(3)`, índices por `(usuario_id, creado_en)` y `(entidad, entidad_id)`.
  - Triggers `auditoria_sin_update` (BEFORE UPDATE) y `auditoria_sin_delete` (BEFORE DELETE) que hacen `SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT = 'La auditoría no se puede modificar'`.
  - `#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)] #[serde(rename_all = "snake_case")] #[sqlx(rename_all = "snake_case")] pub enum Rol { Colaborador, Supervisor, Rrhh, Gerencia, Admin }` en `roles.rs`.
  - `pub struct EventoAuditoria<'a> { pub usuario_id: Option<u64>, pub en_nombre_de: Option<u64>, pub accion: &'a str, pub entidad: &'a str, pub entidad_id: Option<String>, pub valor_anterior: Option<serde_json::Value>, pub valor_nuevo: Option<serde_json::Value>, pub ip: Option<String> }` y `pub async fn registrar<'e, E: sqlx::MySqlExecutor<'e>>(ejecutor: E, evento: EventoAuditoria<'_>) -> Result<(), ErrorApi>`. Se puede llamar con el pool o dentro de una transacción, para que la acción y su auditoría se guarden juntas.
  - Nombres de acción usados en esta rebanada: `login_exitoso`, `login_fallido`, `usuario_bloqueado`, `logout`, `contrasena_cambiada`, `usuario_creado`, `usuario_editado`, `usuario_desactivado`, `usuario_activado`, `usuario_desbloqueado`, `admin_inicial_creado`.

- [ ] **Step 1: Escribir las pruebas que fallan** en `api/tests/auditoria.rs`:

```rust
#[sqlx::test(migrations = "./migrations")]
async fn registrar_guarda_el_evento(pool: MySqlPool) {
    auditoria::registrar(&pool, EventoAuditoria { usuario_id: None, en_nombre_de: None,
        accion: "prueba", entidad: "usuario", entidad_id: Some("7".into()),
        valor_anterior: None, valor_nuevo: Some(json!({"a": 1})), ip: Some("10.0.0.1".into()) }).await.unwrap();
    let (accion, ip): (String, String) = sqlx::query_as("SELECT accion, ip FROM auditoria").fetch_one(&pool).await.unwrap();
    assert_eq!((accion.as_str(), ip.as_str()), ("prueba", "10.0.0.1"));
}

#[sqlx::test(migrations = "./migrations")]
async fn la_auditoria_no_se_puede_modificar_ni_borrar(pool: MySqlPool) {
    // registrar un evento como arriba, luego:
    assert!(sqlx::query("UPDATE auditoria SET accion = 'x'").execute(&pool).await.is_err());
    assert!(sqlx::query("DELETE FROM auditoria").execute(&pool).await.is_err());
}
```

- [ ] **Step 2: Ejecutar y ver que fallan**

Run: `cargo test --test auditoria`
Expected: FAIL (no compila: no existen `auditoria` ni la migración).

- [ ] **Step 3: Implementar** la migración (motor InnoDB, `utf8mb4`), `roles.rs` y `auditoria.rs` (un `INSERT` parametrizado; `creado_en` con `UTC_TIMESTAMP(3)`).

- [ ] **Step 4: Ejecutar y ver que pasan**

Run: `cargo test --test auditoria`
Expected: PASS (2 pruebas).

- [ ] **Step 5: Commit**

```bash
git add api/migrations api/src/auditoria.rs api/src/roles.rs api/src/lib.rs api/tests/auditoria.rs
git commit -m "feat(base): migración inicial y auditoría inmutable"
```

---

### Task 3: Contraseñas, política y token de sesión (lógica pura)

**Files:**
- Create: `api/src/auth/mod.rs`, `api/src/auth/contrasena.rs`, `api/src/auth/token.rs`
- Test: pruebas unitarias en los mismos archivos (`#[cfg(test)] mod pruebas`)

**Interfaces:**
- Produces:
  - `pub fn hashear(contrasena: &str) -> Result<String, ErrorApi>` (Argon2id, sal aleatoria, formato PHC).
  - `pub fn verificar(contrasena: &str, hash: &str) -> bool` (`false` también si el hash está mal formado).
  - `pub fn validar_politica(contrasena: &str) -> Result<(), ErrorApi>`. Si tiene menos de 10 caracteres (contados con `chars().count()`) → `Validacion { codigo: "contrasena_debil", mensaje: "La contraseña debe tener al menos 10 caracteres." }`.
  - `pub fn generar_token() -> String` (32 bytes aleatorios de `OsRng`, codificados en base64 url-safe sin relleno → 43 caracteres).
  - `pub fn hash_token(token: &str) -> String` (SHA-256 en hexadecimal minúscula → 64 caracteres). Agrega los crates `sha2`, `base64` y `rand_core` (con `getrandom`) fijados con `=`.

- [ ] **Step 1: Escribir las pruebas que fallan:**

```rust
#[test] fn hash_y_verificacion() {
    let h = hashear("clave-segura-123").unwrap();
    assert!(h.starts_with("$argon2id$"));
    assert!(verificar("clave-segura-123", &h));
    assert!(!verificar("otra-clave-123", &h));
    assert!(!verificar("clave-segura-123", "no-es-un-hash"));
}
#[test] fn politica_minimo_10() {
    assert!(validar_politica("123456789").is_err());
    assert!(validar_politica("1234567890").is_ok());
    assert!(validar_politica("ñandú-ñandú").is_ok()); // 11 caracteres, más de 11 bytes
}
#[test] fn tokens() {
    let t = generar_token();
    assert_eq!(t.len(), 43);
    assert_ne!(t, generar_token());
    assert_eq!(hash_token("abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
}
```

- [ ] **Step 2: Ejecutar y ver que fallan**

Run: `cargo test --lib auth::`
Expected: FAIL (no compila).

- [ ] **Step 3: Implementar** las cinco funciones con las firmas de arriba.

- [ ] **Step 4: Ejecutar y ver que pasan**

Run: `cargo test --lib auth::`
Expected: PASS (3 pruebas).

- [ ] **Step 5: Commit**

```bash
git add api/src/auth api/Cargo.toml api/Cargo.lock
git commit -m "feat(auth): hash Argon2id, política de contraseña y tokens de sesión"
```

---

### Task 4: Login, sesión, bloqueo, límite por IP, CSRF y admin inicial

**Files:**
- Create: `api/src/auth/limitador.rs`, `api/src/auth/sesion.rs`, `api/src/auth/middleware.rs`, `api/src/auth/rutas.rs`, `api/src/usuarios/{mod,modelo,repo}.rs`
- Modify: `api/src/app.rs`, `api/src/estado.rs`, `api/src/main.rs`
- Test: `api/tests/auth.rs`

**Interfaces:**
- Consumes: `hashear`, `verificar`, `generar_token`, `hash_token` (Tarea 3); `registrar`, `Rol` (Tarea 2); `ErrorApi` (Tarea 1).
- Produces:
  - `pub struct Limitador` con `pub fn nuevo(maximo: u32, ventana: Duration) -> Self` y `pub fn permitir(&self, ip: &str) -> bool`. Usa `Mutex<HashMap<String, (Instant, u32)>>` y una ventana fija. Se usa con `maximo = 10` y `ventana = 60 s`.
  - `usuarios::modelo::Usuario` (todas las columnas de la tabla) y `UsuarioPublico { id, nombre, apellido, cedula, correo, rol, departamento_id, fecha_ingreso, salario_mensual, debe_cambiar_contrasena, bloqueado, activo }` con `Serialize`. **Nunca** incluye el hash.
  - `usuarios::repo::buscar_por_correo(pool, correo: &str) -> Result<Option<Usuario>, ErrorApi>`, `buscar_por_id(pool, id: u64) -> Result<Option<Usuario>, ErrorApi>`, `insertar(ejecutor, nuevo: &NuevoUsuario, hash: &str) -> Result<u64, ErrorApi>`, `existe_admin_activo(pool) -> Result<bool, ErrorApi>`.
  - `sesion::crear(pool, usuario_id: u64) -> Result<String, ErrorApi>` (devuelve el token en claro), `sesion::cerrar(pool, token: &str)`, `sesion::cerrar_otras(pool, usuario_id: u64, token_actual: &str)`.
  - Extractor `pub struct UsuarioActual { pub usuario: Usuario, pub token: String }`, que implementa `FromRequestParts<EstadoApp>`. Lee la cookie `gl_sesion` y busca la sesión por `hash_token`. Si la sesión no existe, si `ultima_actividad` es de hace más de 8 h, o si el usuario está inactivo o bloqueado, responde `NoAutenticado` (y borra la sesión vencida). Si es válida, actualiza `ultima_actividad`.
  - `pub fn exigir_rol(u: &UsuarioActual, roles: &[Rol]) -> Result<(), ErrorApi>` (403 `prohibido`).
  - Middleware `csrf`: en `/api`, los métodos POST, PUT, PATCH y DELETE sin `X-Gestio: 1` → 403 `{"error":"csrf"}`.
  - `fn ip_cliente(headers: &HeaderMap) -> Option<String>`: primer valor de `X-Forwarded-For`.
  - Rutas:
    - `POST /api/auth/login` `{correo, contrasena}`: 200 `UsuarioPublico` + `Set-Cookie`; 401 `credenciales_invalidas` (mismo mensaje exista o no el correo: "Correo o contraseña incorrectos."); 423 `usuario_bloqueado` ("Tu usuario está bloqueado. Pide al administrador que lo desbloquee."); 429 `demasiados_intentos`.
    - `POST /api/auth/logout` → 204 y cookie vencida.
    - `GET /api/auth/yo` → 200 `UsuarioPublico` | 401.
  - Admin inicial en `main.rs`: si `existe_admin_activo` es falso y hay `ADMIN_INICIAL_CORREO` y `ADMIN_INICIAL_CONTRASENA`, crea un usuario `admin` con `nombre="Administrador"`, `apellido="Inicial"`, `cedula="ADMIN-0"` y `debe_cambiar_contrasena = true`, y audita `admin_inicial_creado`.

Comportamiento del login, en este orden: limitador por IP → normalizar correo → buscar → si no existe: auditar `login_fallido` (usuario NULL, `valor_nuevo = {"correo": ...}`) y 401 → si está bloqueado: 423 → si inactivo: 401 → verificar contraseña → si falla: `UPDATE usuarios SET intentos_fallidos = intentos_fallidos + 1, bloqueado = (intentos_fallidos + 1 >= 5) WHERE id = ?`, auditar `login_fallido` y, si quedó bloqueado, también `usuario_bloqueado`; responder 423 si quedó bloqueado o 401 si no → si acierta: `intentos_fallidos = 0`, crear la sesión, auditar `login_exitoso` y poner la cookie (`Secure` según `estado.cookie_segura`).

- [ ] **Step 1: Escribir las pruebas que fallan** en `api/tests/auth.rs`. Agrega a `comun` el helper `crear_usuario(pool, correo, contrasena, rol, debe_cambiar: bool) -> u64` y `login(app, correo, contrasena) -> (StatusCode, Option<String> /*cookie*/)`. Las pruebas:

```rust
login_correcto_pone_cookie_segura            // 200; Set-Cookie contiene "gl_sesion=", "HttpOnly", "SameSite=Strict", "Path=/"
login_ignora_mayusculas_y_espacios           // creado "ana@empresa.com"; login " Ana@Empresa.COM " → 200
contrasena_incorrecta_da_401_y_cuenta        // 401 "credenciales_invalidas"; intentos_fallidos == 1
correo_inexistente_da_el_mismo_401           // mismo código y mensaje que el anterior
quinto_fallo_bloquea_y_luego_ni_la_correcta  // 4×401, 5º → 423; luego contraseña correcta → 423; existe fila auditoria 'usuario_bloqueado'
fallos_simultaneos_no_pierden_cuenta         // 5 logins fallidos lanzados con futures::join_all → intentos_fallidos == 5 y bloqueado
login_exitoso_reinicia_intentos              // 2 fallos, 1 acierto → intentos_fallidos == 0
yo_sin_cookie_da_401
yo_con_cookie_devuelve_usuario_sin_hash      // el JSON no tiene la clave "hash_contrasena"
logout_invalida_la_sesion                    // después de logout, /yo con la misma cookie → 401
sesion_inactiva_8h_vence                     // UPDATE sesiones SET ultima_actividad = UTC_TIMESTAMP(3) - INTERVAL 481 MINUTE → /yo 401
post_sin_x_gestio_da_403_csrf                // POST /api/auth/logout sin el encabezado → 403 {"error":"csrf"}
limite_por_ip                                // 10 logins con pedir_desde("10.0.0.9") → el 11º da 429; desde 10.0.0.1 sigue respondiendo 401/200
login_y_logout_quedan_auditados              // filas 'login_exitoso' y 'logout' con usuario_id e ip
admin_inicial_se_crea_una_sola_vez           // llamar crear_admin_inicial dos veces → 1 admin
```

(`crear_admin_inicial(pool, &config)` se expone desde `lib.rs` para poder probarlo.)

- [ ] **Step 2: Ejecutar y ver que fallan**

Run: `cargo test --test auth`
Expected: FAIL (no compila).

- [ ] **Step 3: Implementar** limitador, repositorio de usuarios, sesión y extractor, middleware, rutas y admin inicial, con las interfaces y el orden de arriba.

- [ ] **Step 4: Ejecutar y ver que pasan**

Run: `cargo test --test auth`
Expected: PASS (15 pruebas).

- [ ] **Step 5: Commit**

```bash
git add api/
git commit -m "feat(auth): login con sesión en cookie, bloqueo, límite por IP, CSRF y admin inicial"
```

---

### Task 5: Gestión de usuarios (solo Admin)

**Files:**
- Create: `api/src/usuarios/rutas.rs`
- Modify: `api/src/usuarios/{modelo,repo}.rs`, `api/src/app.rs`
- Test: `api/tests/usuarios.rs`

**Interfaces:**
- Consumes: `exigir_rol`, `UsuarioActual`, `registrar`, `hashear`, `validar_politica`.
- Produces:
  - `NuevoUsuario { nombre, apellido, cedula, correo, rol: Rol, departamento_id: Option<u64>, fecha_ingreso: Option<NaiveDate>, salario_mensual: Option<Decimal>, contrasena_inicial: String }` (`Deserialize`).
  - `CambiosUsuario { nombre, apellido, cedula, correo, rol, departamento_id, fecha_ingreso, salario_mensual }`, todos `Option` (`Deserialize`).
  - Rutas (todas exigen `Rol::Admin`, si no → 403):
    - `GET /api/usuarios` → 200 `[UsuarioPublico]`, ordenados por apellido y nombre.
    - `POST /api/usuarios` → 201 `UsuarioPublico`. El usuario se crea con `debe_cambiar_contrasena = true`.
    - `PUT /api/usuarios/{id}` → 200 `UsuarioPublico`.
    - `POST /api/usuarios/{id}/desactivar` → 200 y cierra todas sus sesiones. `POST /api/usuarios/{id}/activar` → 200.
    - `POST /api/usuarios/{id}/desbloquear` → 200 (`bloqueado = false`, `intentos_fallidos = 0`).
  - Validaciones (400): `nombre` y `apellido` de 1 a 80 caracteres tras `trim`; `cedula` de 1 a 20; `correo` con un `@` y un punto después de él, máximo 160; `salario_mensual` ≥ 0 con 2 decimales; `contrasena_inicial` cumple la política. Correo repetido (tras normalizarlo) → 409 `correo_duplicado`; cédula repetida → 409 `cedula_duplicada`. Lo detecta el error de clave única de MariaDB (código 1062) y lo traduce, no una consulta previa.
  - Último admin: desactivar al último Admin activo, o cambiarle el rol → 409 `ultimo_admin` ("Debe quedar al menos un administrador activo.").
  - Auditoría: `usuario_creado` (`valor_nuevo` = `UsuarioPublico`), `usuario_editado` (`valor_anterior` y `valor_nuevo` con **solo los campos que cambiaron**), `usuario_desactivado`, `usuario_activado`, `usuario_desbloqueado`. Cada acción y su auditoría van en la misma transacción.

- [ ] **Step 1: Escribir las pruebas que fallan** en `api/tests/usuarios.rs`:

```rust
solo_admin_puede_listar                       // colaborador → 403; admin → 200
crear_usuario_devuelve_201_sin_hash_y_debe_cambiar
crear_con_correo_repetido_en_otra_forma_da_409  // "luis@x.com" y luego " LUIS@x.com " → 409 "correo_duplicado"
crear_con_cedula_repetida_da_409
crear_con_datos_invalidos_da_400              // correo "sin-arroba" → 400; salario -1 → 400; contraseña corta → 400 "contrasena_debil"
editar_audita_solo_lo_que_cambio              // cambiar solo el apellido → valor_anterior == {"apellido": "Viejo"}, valor_nuevo == {"apellido": "Nuevo"}
desactivar_cierra_sus_sesiones                // usuario logueado; admin lo desactiva; su /yo → 401; su login → 401
desbloquear_permite_entrar_de_nuevo           // 5 fallos → 423; desbloquear; login correcto → 200
no_se_puede_dejar_sin_admin                   // único admin se desactiva a sí mismo → 409 "ultimo_admin"; cambiarse el rol → 409
usuario_inexistente_da_404
```

Los helpers de `comun` crean al admin de prueba con `debe_cambiar = false`.

- [ ] **Step 2: Ejecutar y ver que fallan**

Run: `cargo test --test usuarios`
Expected: FAIL.

- [ ] **Step 3: Implementar** las rutas y el repositorio.

- [ ] **Step 4: Ejecutar todas las pruebas de la API**

Run: `cargo test`
Expected: PASS (todas).

- [ ] **Step 5: Commit**

```bash
git add api/
git commit -m "feat(usuarios): gestión de usuarios por el Admin con auditoría"
```

---

### Task 6: Cambio de contraseña obligatorio

**Files:**
- Modify: `api/src/auth/rutas.rs`, `api/src/auth/middleware.rs`, `api/src/app.rs`
- Test: `api/tests/auth.rs` (agregar)

**Interfaces:**
- Consumes: `UsuarioActual`, `validar_politica`, `hashear`, `verificar`, `sesion::cerrar_otras`; `GET /api/usuarios` (Tarea 5) como ruta protegida en las pruebas.
- Produces:
  - `POST /api/auth/cambiar-contrasena` `{actual, nueva}` → 204. Errores: 400 `contrasena_actual_incorrecta`, 400 `contrasena_debil`, 400 `contrasena_igual` ("La nueva contraseña debe ser distinta de la actual."). Pone `debe_cambiar_contrasena = false`, cierra las **otras** sesiones del usuario y audita `contrasena_cambiada` (sin guardar ninguna contraseña).
  - Middleware `exigir_cambio`: si `UsuarioActual.usuario.debe_cambiar_contrasena` es verdadero, toda ruta `/api/*` excepto `/api/auth/yo`, `/api/auth/logout`, `/api/auth/cambiar-contrasena` y `/api/salud` → 403 `debe_cambiar_contrasena`.

- [ ] **Step 1: Escribir las pruebas que fallan:**

```rust
con_debe_cambiar_otras_rutas_dan_403          // admin con debe_cambiar=true: GET /api/usuarios → 403 "debe_cambiar_contrasena"; /api/auth/yo → 200
cambiar_contrasena_libera_el_acceso           // cambiar → 204; GET /api/usuarios → 200
cambiar_con_actual_incorrecta_da_400
cambiar_a_contrasena_corta_da_400_debil
cambiar_a_la_misma_da_400_igual
cambiar_cierra_las_otras_sesiones             // dos logins (cookies A y B); cambiar con A; /yo con B → 401; /yo con A → 200
```


- [ ] **Step 2: Ejecutar y ver que fallan**

Run: `cargo test --test auth cambiar`
Expected: FAIL.

- [ ] **Step 3: Implementar** la ruta y el middleware.

- [ ] **Step 4: Ejecutar y ver que pasan**

Run: `cargo test --test auth`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add api/
git commit -m "feat(auth): cambio de contraseña obligatorio en el primer ingreso"
```

---

### Task 7: App Flutter web, nginx, login y cambio de contraseña

**Files:**
- Create: `infra/nginx/default.conf`, el proyecto `app/` (`flutter create --platforms=web --org pa.gestiolibre app`; después se borran `app/test/widget_test.dart` y el contador de ejemplo), `app/lib/{main.dart, tema/tema.dart, api/cliente_api.dart, auth/sesion.dart, auth/pantalla_login.dart, auth/pantalla_cambiar_contrasena.dart, navegacion/rutas.dart, inicio/pantalla_inicio.dart}`, `app/assets/fuentes/` (Plus Jakarta Sans variable, licencia OFL, incluida en el repo junto con su `OFL.txt`)
- Modify: `docker-compose.yml` (servicio `web`)
- Test: `app/test/auth/pantalla_login_test.dart`, `app/test/navegacion/rutas_test.dart`

**Interfaces:**
- Consumes: `POST /api/auth/login`, `GET /api/auth/yo`, `POST /api/auth/logout`, `POST /api/auth/cambiar-contrasena` (Tareas 4 y 6).
- Produces:
  - `class ErrorApi implements Exception { final int estado; final String codigo; final String mensaje; }`.
  - `class ClienteApi { ClienteApi({http.Client? cliente, String base = '/api'}); Future<dynamic> get(String ruta); Future<dynamic> post(String ruta, [Object? cuerpo]); Future<dynamic> put(String ruta, Object cuerpo); }`. Siempre envía `Content-Type: application/json` y `X-Gestio: 1`. Si la respuesta no es 2xx, lanza `ErrorApi` leyendo el JSON de error; si el JSON no se puede leer, usa `codigo: 'desconocido'` y `mensaje: 'Ocurrió un error inesperado. Intenta de nuevo.'`. Un 401 en cualquier ruta que no sea login deja la sesión en `null`.
  - `class UsuarioSesion { final int id; final String nombre; final String apellido; final String correo; final String rol; final bool debeCambiarContrasena; factory UsuarioSesion.fromJson(Map<String, dynamic>); }`.
  - `final clienteApiProvider = Provider<ClienteApi>(...)`; `final sesionProvider = AsyncNotifierProvider<SesionNotifier, UsuarioSesion?>(...)`, con los métodos `iniciar(correo, contrasena)`, `cerrar()`, `cambiarContrasena(actual, nueva)` y `build()` que llama a `/auth/yo` (401 → `null`).
  - `GoRouter crearRutas(Ref ref)` con las rutas `/login`, `/cambiar-contrasena`, `/` (inicio) y `/usuarios` (Tarea 8). Redirecciones: sin sesión → `/login`; con `debeCambiarContrasena` → `/cambiar-contrasena`; con sesión en `/login` → `/`; `/usuarios` sin rol `admin` → `/`.
  - `ThemeData temaGestio()`: primario `#1B365D`, secundario `#00A896`, fondo `#F8FAFC`, error `#EF4444`, advertencia `#F59E0B`, fuente `PlusJakartaSans`, bordes redondeados de 12.
  - nginx (`default.conf`): `root /usr/share/nginx/html` (montado desde `./app/build/web`, solo lectura); `try_files $uri $uri/ /index.html`; `location /api/ { proxy_pass http://api:8000; proxy_set_header X-Forwarded-For $remote_addr; }` (**reemplaza** el encabezado, no lo agrega, para que no se pueda falsificar la IP); encabezados `Content-Security-Policy: default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; font-src 'self'; connect-src 'self'; frame-ancestors 'none'; base-uri 'self'`, `X-Content-Type-Options: nosniff`, `Referrer-Policy: same-origin`. Servicio `web` con `nginx:1.27-alpine` y puerto `127.0.0.1:8080:80`.
  - **Desarrollo local por http:** como `localhost:8080` no es https, el `.env` de desarrollo usa `COOKIE_SEGURA=false`. Los navegadores aceptan cookies `Secure` en `http://localhost`, pero se deja la opción por si se usa otra dirección.
  - Textos de la pantalla de login: título "Gestio Libre", campos "Correo" y "Contraseña", botón "Iniciar sesión". El error se muestra con el `mensaje` que manda la API. Pantalla de cambio: "Cambia tu contraseña", campos "Contraseña actual", "Nueva contraseña" y "Repite la nueva contraseña". Si no coinciden, "Las contraseñas no coinciden.", sin llamar a la API. Ayuda: "Mínimo 10 caracteres."
  - Inicio: "Hola, {nombre}" y el rol en español (`colaborador` → "Colaborador", `supervisor` → "Supervisor", `rrhh` → "Recursos Humanos", `gerencia` → "Gerencia", `admin` → "Administrador").

- [ ] **Step 1: Escribir las pruebas que fallan** (con `http/testing.dart` `MockClient` inyectado en `clienteApiProvider` mediante `ProviderScope(overrides: ...)`):

```dart
testWidgets('login muestra el mensaje de error de la API', ...);
  // MockClient responde 401 {"error":"credenciales_invalidas","mensaje":"Correo o contraseña incorrectos."}
  // escribir correo y contraseña, tocar "Iniciar sesión" → find.text('Correo o contraseña incorrectos.') findsOneWidget
testWidgets('login envía X-Gestio y el correo escrito', ...);
  // capturar la petición: headers['X-Gestio'] == '1'; jsonDecode(body)['correo'] == 'ana@empresa.com'
testWidgets('sin sesión redirige a /login', ...);           // /auth/yo → 401 → se ve "Iniciar sesión"
testWidgets('con debe cambiar redirige a /cambiar-contrasena', ...);  // /auth/yo → 200 con debe_cambiar_contrasena: true → "Cambia tu contraseña"
testWidgets('colaborador no puede abrir /usuarios', ...);   // rol colaborador, ir a /usuarios → termina en inicio ("Hola, Ana")
testWidgets('cambio con contraseñas distintas no llama a la API', ...); // "Las contraseñas no coinciden." y 0 peticiones POST
```

- [ ] **Step 2: Ejecutar y ver que fallan**

Run: `cd app; flutter test`
Expected: FAIL.

- [ ] **Step 3: Implementar** con las interfaces de arriba. Dependencias en `pubspec.yaml`, con versión exacta: `flutter_riverpod`, `go_router`, `http`.

- [ ] **Step 4: Ejecutar y ver que pasan**

Run: `flutter test`
Expected: PASS (6 pruebas).

- [ ] **Step 5: Probar de punta a punta**

Run: `cd app; flutter build web --release; cd ..; docker compose up -d --build`
Expected: en `http://localhost:8080` aparece el login. Con el admin inicial del `.env`, se pide cambiar la contraseña y después se ve "Hola, Administrador". En las herramientas del navegador, la cookie `gl_sesion` aparece como `HttpOnly`.

- [ ] **Step 6: Commit**

```bash
git add app/ infra/ docker-compose.yml
git commit -m "feat(web): app Flutter con login, cambio de contraseña y nginx"
```

---

### Task 8: Barra superior por rol y pantalla de usuarios (Admin)

**Files:**
- Create: `app/lib/navegacion/barra_superior.dart`, `app/lib/usuarios/{usuarios_api.dart, pantalla_usuarios.dart, formulario_usuario.dart}`
- Modify: `app/lib/navegacion/rutas.dart`, `app/lib/inicio/pantalla_inicio.dart`
- Test: `app/test/usuarios/pantalla_usuarios_test.dart`

**Interfaces:**
- Consumes: `ClienteApi`, `sesionProvider`; rutas `/api/usuarios*` (Tarea 5).
- Produces:
  - `class UsuarioAdmin` (modelo de `UsuarioPublico`, con `fromJson`).
  - `class UsuariosApi { Future<List<UsuarioAdmin>> listar(); Future<UsuarioAdmin> crear(Map<String, dynamic> datos); Future<UsuarioAdmin> editar(int id, Map<String, dynamic> cambios); Future<void> desactivar(int id); Future<void> activar(int id); Future<void> desbloquear(int id); }`.
  - `BarraSuperior`: logo y texto "Gestio Libre" a la izquierda; menú según el rol (en esta rebanada solo "Inicio" para todos y "Usuarios" para `admin`; las rebanadas siguientes agregan entradas a una lista `entradasMenu(String rol)`); a la derecha, nombre del usuario y "Cerrar sesión".
  - Pantalla de usuarios: tabla con las columnas Nombre, Correo, Cédula, Rol, Estado ("Activo" / "Inactivo" / "Bloqueado") y Acciones (Editar, Desactivar o Activar, Desbloquear solo si está bloqueado); botón "Nuevo usuario" que abre `FormularioUsuario` en un diálogo. Campos: nombre, apellido, cédula, correo, rol (lista con los 5 roles en español), fecha de ingreso, salario mensual y contraseña inicial (solo al crear). Departamento queda oculto hasta la rebanada 1. Los errores 400 y 409 se muestran con el `mensaje` de la API junto al formulario.

- [ ] **Step 1: Escribir las pruebas que fallan:**

```dart
testWidgets('admin ve la tabla de usuarios con su estado', ...);   // GET /api/usuarios → 2 usuarios, uno bloqueado → "Bloqueado" y botón "Desbloquear" visibles una vez
testWidgets('colaborador no ve "Usuarios" en el menú', ...);
testWidgets('crear usuario con correo repetido muestra el mensaje 409', ...); // POST → 409 {"error":"correo_duplicado","mensaje":"Ya existe un usuario con ese correo."} → texto visible y el diálogo sigue abierto
testWidgets('desbloquear llama a la API y refresca la tabla', ...); // POST /api/usuarios/2/desbloquear y luego un nuevo GET
```

- [ ] **Step 2: Ejecutar y ver que fallan**

Run: `flutter test test/usuarios`
Expected: FAIL.

- [ ] **Step 3: Implementar.**

- [ ] **Step 4: Ejecutar y ver que pasan**

Run: `flutter test`
Expected: PASS (todas).

- [ ] **Step 5: Commit**

```bash
git add app/
git commit -m "feat(web): barra superior por rol y gestión de usuarios"
```

---

### Task 9: Revisión de dependencias, README y verificación final

**Files:**
- Create: `deny.toml`
- Modify: `README.md` (sección "Comandos")

- [ ] **Step 1: `deny.toml`:** solo se permiten las licencias MIT, Apache-2.0, Apache-2.0 WITH LLVM-exception, BSD-2-Clause, BSD-3-Clause, ISC, Unicode-3.0, Zlib y CDLA-Permissive-2.0; `advisories` con `yanked = "deny"`; `bans` con `multiple-versions = "warn"`; `sources` solo crates.io.
- [ ] **Step 2: Verificar**

Run: `cd api; cargo deny check; cargo clippy --all-targets -- -D warnings; cargo test; cd ../app; flutter analyze; flutter test`
Expected: sin errores ni hallazgos; todas las pruebas pasan.

- [ ] **Step 3: README, sección "Comandos"** con lo siguiente:
  - copiar `.env.example` a `.env` y completarlo;
  - `docker compose up -d mariadb`;
  - pruebas de la API: `cd api; $env:DATABASE_URL="mysql://root:<clave>@127.0.0.1:3306/gestio"; cargo test`;
  - compilar la web: `cd app; flutter build web --release`;
  - levantar todo: `docker compose up -d --build`;
  - abrir `http://localhost:8080`.
- [ ] **Step 4: Recorrido manual** desde una base de datos vacía (`docker compose down -v`):
  1. Se levanta todo.
  2. El admin inicial entra y cambia su contraseña.
  3. Crea un colaborador.
  4. El colaborador entra en otra ventana privada y cambia su contraseña.
  5. Falla 5 veces y queda bloqueado.
  6. El admin lo desbloquea y el colaborador vuelve a entrar.
  7. El admin lo desactiva y su sesión se cierra.
  8. `docker compose exec mariadb mariadb -uroot -p gestio -e "SELECT accion, usuario_id, ip FROM auditoria ORDER BY id"` muestra todas esas acciones.
- [ ] **Step 5: Commit y pull request**

```bash
git add deny.toml README.md
git commit -m "chore(base): cargo deny y comandos en el README"
git push -u origin rebanada-0-base
gh pr create --title "Rebanada 0: base" --body "Cierra #1"
```
