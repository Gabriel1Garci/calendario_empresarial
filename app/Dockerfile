# Compilación de Flutter en una etapa y servidor nginx en otra, para que la imagen final sea pequeña
# y no haga falta Flutter ni la carpeta app/build en la máquina que despliega.
FROM debian:trixie-slim AS compilacion

RUN apt-get update \
    && apt-get install -y --no-install-recommends git curl unzip xz-utils ca-certificates libglu1-mesa \
    && rm -rf /var/lib/apt/lists/*

# Misma versión de Flutter que en infra/flutter/Dockerfile y en el equipo de desarrollo.
RUN git clone --depth 1 --branch 3.50.1 https://github.com/flutter/flutter.git /flutter
ENV PATH=/flutter/bin:$PATH

# Solo la web (sin Android, iOS ni escritorio).
RUN git config --global --add safe.directory /flutter \
    && flutter config --no-analytics --no-cli-animations \
    && flutter precache --no-android --no-ios --no-linux --no-windows --no-macos --no-fuchsia \
    && flutter --version

WORKDIR /app
# Primero solo las dependencias, para que Docker reutilice esta capa si el código cambia.
COPY pubspec.yaml pubspec.lock ./
RUN flutter pub get
COPY . .
# "--no-web-resources-cdn": CanvasKit va dentro de build/web (la CSP de nginx solo permite el mismo origen).
RUN flutter build web --release --no-web-resources-cdn

FROM nginx:1.27-alpine
# "nginx" es un contexto adicional definido en docker-compose.yml (carpeta infra/nginx).
COPY --from=nginx default.conf /etc/nginx/conf.d/default.conf
COPY --from=compilacion /app/build/web /usr/share/nginx/html
EXPOSE 80
