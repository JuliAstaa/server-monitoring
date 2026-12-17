# Deploying Calm Infrastructure

One process serves the dashboard and the API on the same origin (`STATIC_DIR`), so there is
no CORS and the session cookie just works. PostgreSQL runs elsewhere (`DATABASE_URL`).
Pick **A** (systemd, no containers) or **B** (Docker).

## 0. Before either

1. A PostgreSQL database and user for Calm (migrations run on start with `AUTO_MIGRATE=true`).
2. A Proxmox API token: user `calm@pve`, token `dashboard`, privilege separation on, role
   `PVEAuditor` on `/` (read-only). For power actions later also `VM.PowerMgmt` on `/vms`.
3. `/etc/calm/calm.env` from `deploy/calm.env.example`, `chmod 600`. Generate
   `CALM_MASTER_KEY` with `openssl rand -base64 32` and keep a copy somewhere safe.

## A. systemd

Build on any machine with Rust and Node (or on the server itself):

```sh
(cd frontend && npm ci && VITE_API_MODE=http VITE_API_BASE_URL=/api/v1 npm run build)
(cd backend && cargo build --release --locked)
```

Install on the server:

```sh
sudo useradd --system --no-create-home --shell /usr/sbin/nologin calm
sudo install -d -o root -g root /opt/calm/bin /opt/calm/web
sudo install -m 0755 backend/target/release/calm-backend /opt/calm/bin/
sudo cp -r frontend/build/. /opt/calm/web/
sudo install -d -m 0750 -o root -g calm /etc/calm
sudo install -m 0640 -o root -g calm calm.env /etc/calm/calm.env
sudo install -m 0644 deploy/calm-backend.service /etc/systemd/system/
sudo systemctl daemon-reload && sudo systemctl enable --now calm-backend
journalctl -u calm-backend -f
```

Updating: replace `/opt/calm/bin/calm-backend` and `/opt/calm/web/`, then
`sudo systemctl restart calm-backend`. Unfinished power actions are resumed after a restart.

## B. Docker

```sh
docker build -t calm-infrastructure .
docker compose -f deploy/docker-compose.yml up -d
```

## First administrator

There is no sign-up page. On the server (the password is prompted, never an argument):

```sh
# systemd install
sudo bash -c 'set -a; . /etc/calm/calm.env; set +a; exec /opt/calm/bin/calm-backend user add admin@pve --role Administrator --name "Your Name"'
# Docker
docker compose -f deploy/docker-compose.yml run --rm -it calm user add admin@pve --role Administrator
```

Other commands: `user list`, `user passwd <name@pve>`, `user disable <name@pve>`,
`user enable <name@pve>`. Roles: `Viewer` (read), `Operator` (+ power actions),
`Administrator` (+ settings, users).

## HTTPS

`deploy/Caddyfile` puts Caddy in front with HTTPS. With it, keep `BIND_ADDR=127.0.0.1:8080`
and `TRUST_PROXY=true`. Without HTTPS on a trusted LAN, set `COOKIE_SECURE=false`, or the
browser will not send the session cookie over `http://`.

## Checks

- `curl http://127.0.0.1:8080/healthz` → `{"status":"ok"}` (process up)
- `curl http://127.0.0.1:8080/readyz` → `{"status":"ready"}` (database reachable)
- Settings → Proxmox connection → **Test connection**

## Backups

Everything worth keeping is in PostgreSQL (`pg_dump`), plus `CALM_MASTER_KEY`: without that
key a token secret saved through Settings cannot be decrypted (enter it again if lost).
