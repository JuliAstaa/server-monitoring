# syntax=docker/dockerfile:1
# Calm Infrastructure: one image with the API and the built dashboard (served same-origin).
#   docker build -t calm-infrastructure .
#   docker run --env-file /etc/calm/calm.env -p 8080:8080 calm-infrastructure
# No secrets are baked in: configuration comes from the environment at run time.

FROM node:24-trixie-slim AS web
WORKDIR /src/frontend
COPY frontend/package.json frontend/package-lock.json ./
RUN npm ci --no-audit --no-fund
COPY frontend/ ./
# The dashboard talks to the API on the same origin.
ENV VITE_API_MODE=http VITE_API_BASE_URL=/api/v1
RUN npm run build

FROM rust:1.100-slim-trixie AS api
WORKDIR /src/backend
COPY backend/ ./
# Queries are checked against the committed .sqlx/ cache: no database during the build
# (also set in backend/.cargo/config.toml).
ENV SQLX_OFFLINE=true
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/backend/target \
    cargo build --release --locked && cp target/release/calm-backend /calm-backend

FROM debian:trixie-slim
RUN apt-get update \
 && apt-get install -y --no-install-recommends ca-certificates \
 && rm -rf /var/lib/apt/lists/* \
 && useradd --system --uid 10001 --no-create-home --shell /usr/sbin/nologin calm
COPY --from=api /calm-backend /usr/local/bin/calm-backend
COPY --from=web /src/frontend/build /app/web
ENV APP_ENV=production \
    BIND_ADDR=0.0.0.0:8080 \
    STATIC_DIR=/app/web
USER calm
EXPOSE 8080
ENTRYPOINT ["calm-backend"]
