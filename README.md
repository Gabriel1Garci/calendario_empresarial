# Gestio Libre (calendario_empresarial)

Aplicación multiempresa (SaaS) para que los colaboradores de una empresa soliciten **vacaciones** y **permisos**, registren **ausencias**, y para que jefes de área y RRHH las revisen y aprueben. La app valida automáticamente los límites de personas libres por área, los feriados del país, los horarios de cada área y el saldo de vacaciones calculado por fecha de ingreso.

## Tecnologías

- **Backend:** Rust (Axum + SQLx)
- **Base de datos:** MariaDB 11.4 en Docker
- **Apps:** Flutter (empresa: Android + Windows; panel del Admin: web)

## Reglas del proyecto

- **Seguridad primero:** se sigue OWASP Top 10 / ASVS nivel 2.
- **Dependencias mínimas:** solo las necesarias, versiones fijadas y revisadas con `cargo deny check`. No se usa npm; si alguna vez hace falta JavaScript, se usa pnpm.
- **Código en español** y fácil de leer y modificar por cualquier persona.
- **Secretos fuera del repositorio:** las claves van en `.env`, que nunca se sube.

## Requisitos para desarrollar (Windows)

- Git
- Docker Desktop
- Visual Studio Build Tools con "Desarrollo de escritorio con C++"
- Rust (instalado con `rustup`, toolchain MSVC)
- `cargo-deny` (`cargo install --locked cargo-deny`)

## Comandos

Se agregarán a medida que se construya la Fase 1: levantar Docker, ejecutar pruebas y revisar dependencias.
