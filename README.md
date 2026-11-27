# Gestio Libre

Aplicación web para **una sola empresa** en Panamá: vacaciones, permisos, ausencias, horas extra y planilla quincenal. Es un proyecto universitario de Tópicos Especiales (entrega: 14 de diciembre de 2026).

## Qué existe hasta la Rebanada 0

- Inicio y cierre de sesión (con bloqueo tras 5 intentos fallidos).
- Cambio de contraseña.
- Gestión de usuarios (crear, editar, desbloquear, desactivar) según el rol.
- Auditoría de las acciones importantes.

Vacaciones, permisos, ausencias, horas extra y planilla se construirán en las siguientes rebanadas.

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

4. Revisión de dependencias con cargo-deny (la primera vez se instala en el volumen persistente; hace falta `git` dentro del contenedor):

       docker compose run --rm rust sh -c "cargo install --locked --root /target/herramientas cargo-deny"
       docker compose run --rm rust sh -c "apt-get update -qq && apt-get install -y -qq git ca-certificates && /target/herramientas/bin/cargo-deny check"

   Dos avisos (RUSTSEC-2023-0071 de `rsa` y RUSTSEC-2026-0543 de `chrono`) se ignoran a propósito; las razones están en `api/deny.toml`.

5. Compilar la web:

       cd app; flutter build web --release --no-web-resources-cdn

6. Levantar todo:

       docker compose up -d --build

7. Abrir http://localhost:8080
8. Pruebas de Flutter:

       cd app; flutter test

## Recorrido manual

Desde una base de datos vacía:

1. Se levanta todo.
2. El admin inicial entra y cambia su contraseña.
3. Crea un colaborador.
4. El colaborador entra en otra ventana privada y cambia su contraseña.
5. Falla 5 veces y queda bloqueado.
6. El admin lo desbloquea y el colaborador vuelve a entrar.
7. El admin lo desactiva y su sesión se cierra.
8. La auditoría muestra todas esas acciones (pide la contraseña de root):

       docker compose exec mariadb mariadb -uroot -p gestion -e "SELECT accion, usuario_id, ip FROM auditoria ORDER BY id"

## Pruebas de punta a punta

Las pruebas con Playwright están en `QA/`: `.\QA\correr.ps1` (agrega `-Ver` para mirar el flujo en un navegador). Detalles en [QA/README.md](QA/README.md).

## Documentación

Las especificaciones están en `docs/superpowers/specs` y los planes en `docs/superpowers/plans`.
