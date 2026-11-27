# Compilación en una etapa y ejecución en otra, para que la imagen final sea pequeña.
FROM rust:1.100-slim-trixie AS compilacion
WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY src ./src
COPY migrations ./migrations
RUN cargo build --release

FROM debian:trixie-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --no-create-home gestio
WORKDIR /app
COPY --from=compilacion /app/target/release/gestio_api /app/gestio_api
COPY --from=compilacion /app/migrations /app/migrations
USER gestio
EXPOSE 8000
CMD ["/app/gestio_api"]
