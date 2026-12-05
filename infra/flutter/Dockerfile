# Imagen para correr "flutter test" y "flutter analyze" dentro de Docker: en Windows, Smart App Control
# bloquea flutter_tester.exe (desde 2026-12-05). Misma versión de Flutter que en el equipo de desarrollo.
FROM debian:trixie-slim

RUN apt-get update \
    && apt-get install -y --no-install-recommends git curl unzip xz-utils ca-certificates libglu1-mesa \
    && rm -rf /var/lib/apt/lists/*

RUN git clone --depth 1 --branch 3.50.1 https://github.com/flutter/flutter.git /flutter
ENV PATH=/flutter/bin:$PATH

# Solo lo necesario para pruebas y análisis (sin Android, iOS ni escritorio).
RUN git config --global --add safe.directory /flutter \
    && flutter config --no-analytics --no-cli-animations \
    && flutter precache --no-android --no-ios --no-linux --no-windows --no-macos --no-fuchsia --no-web \
    && flutter --version
