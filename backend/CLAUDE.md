# CLAUDE.md: Calm Infrastructure (Rust backend)

Instructions for Claude agents working in `backend/`. Read this file fully before writing code.
The frontend has its own `frontend/CLAUDE.md` (SvelteKit). This file covers only the Rust API server.

## 1. What this service is

A Rust HTTP API that sits between the **Calm Infrastructure** Svelte SPA and the infrastructure it manages:

```
Svelte SPA ──HTTP/JSON──▶ Rust API (Axum) ──▶ Proxmox VE API (live state, power actions, tasks)
                                   │         ──▶ Prometheus (history: node_exporter + pve-exporter)
                                   └────────▶ PostgreSQL (settings, users, sessions, tasks, activity log)
```

Responsibilities:
- Serve the JSON contract the frontend already uses (section 3). **The contract is the source of truth.**
- Read live cluster state from Proxmox, cache it, and compute rates.
- Run the four power actions (start, shutdown, reboot, stop) as tracked Proxmox tasks.
- Serve historical metrics from Prometheus, with Proxmox RRD data as fallback.
- Persist settings, users, sessions, task records and an audit/activity log in PostgreSQL.
- Keep Proxmox credentials secret end to end.

Out of scope unless the user asks: creating/deleting/migrating guests, console/VNC, backups, snapshots, firewall rules, HA management.

## 2. Repository layout (monorepo)

```
calm-infrastructure/
  frontend/            SvelteKit app (has its own CLAUDE.md)
  backend/             this service
    Cargo.toml
    .env.example
    migrations/        sqlx migrations (timestamped)
    src/
      main.rs          config, tracing, DB pool, AppState, router, graceful shutdown
      config.rs        typed config from env
      error.rs         AppError + IntoResponse ({ code, message })
      state.rs         AppState (Arc<dyn Trait> ports + snapshot cache)
      routes/          one module per resource: connection, summary, metrics, nodes, instances, tasks, storage, network, activity, settings, users, auth, health
      domain/          DTOs mirroring frontend types.ts (Serialize, camelCase)
      services/        business logic: summary/health, power actions, task watcher, settings
      proxmox/         Proxmox client trait + reqwest impl + raw response types + mappers
      metrics/         MetricsProvider trait + Prometheus impl + Proxmox RRD fallback
      store/           sqlx repositories (settings, users, sessions, tasks, activity)
      poller.rs        background loop that refreshes the cluster snapshot
      security/        secret encryption, password hashing, session auth, RBAC extractor
    tests/
      fixtures/        sample Proxmox / Prometheus JSON (redacted)
      api_*.rs         integration tests (wiremock + test DB)
  docker-compose.yml   postgres (+ optional prometheus, pve-exporter) for local dev
```

Start as a single binary crate with these modules and trait boundaries. Split into a Cargo workspace only if compile times or reuse demand it.

## 3. The contract (read this before writing any handler)

The frontend defines the API in two files. Copy them into `backend/docs/contract/` for reference and keep them in sync:

- `frontend/src/lib/api/types.ts`: every request/response type.
- `frontend/src/lib/api/http-client.ts`: the endpoint list in its header comment.

Conventions (from `types.ts`):
- JSON field names are **camelCase**: `#[serde(rename_all = "camelCase")]` on every DTO.
- Enums serialize exactly as the TS string unions spell them (`#[serde(rename_all = "lowercase")]` or explicit `#[serde(rename = "...")]`). Error codes are snake_case (`metrics_unavailable`); role names are capitalized (`Administrator`).
- Sizes in **bytes**, rates in **bytes per second**, durations in **seconds**, CPU and usage ratios **0..1**.
- Timestamps are ISO 8601 strings (`chrono::DateTime<Utc>` / `time::OffsetDateTime` with RFC 3339), except chart points: `MetricPoint.t` is **epoch milliseconds**.
- Optional fields are omitted when absent: `#[serde(skip_serializing_if = "Option::is_none")]`.

Endpoints (prefix `/api/v1`):

| Method | Path | Response | Notes |
|---|---|---|---|
| GET | `/connection` | `ConnectionState` | healthy / error / disconnected, latency, message |
| GET | `/summary` | `ClusterSummary` | counts, health issues, totals, trends |
| GET | `/metrics/cluster?range=1h\|6h\|24h\|7d` | `MetricPoint[]` | |
| GET | `/nodes` | `ProxmoxNode[]` | |
| GET | `/nodes/{node}` | `ProxmoxNode` | 404 `not_found` |
| GET | `/nodes/{node}/metrics?range=` | `MetricPoint[]` | `[]` when offline / no history |
| GET | `/instances?type=&node=&status=` | `Instance[]` | `type` is `qemu` or `lxc` |
| GET | `/instances/{type}/{vmid}` | `InstanceDetail` | |
| GET | `/instances/{type}/{vmid}/metrics?range=` | `MetricPoint[]` | |
| POST | `/instances/{type}/{vmid}/actions` | **202** `Task` | body `{ "action": "start"\|"shutdown"\|"reboot"\|"stop", "node": "pve-01" }` |
| GET | `/tasks/{id}` | `Task` | `id` is the URL-encoded UPID |
| GET | `/storage` | `StoragePool[]` | shared pools once, `node: "*"` |
| GET | `/network/interfaces` | `NetworkInterface[]` | |
| GET | `/network/metrics?range=&interface=` | `MetricPoint[]` | interface id `node:iface` |
| GET | `/activity?search=&since=&user=&resourceType=&resourceId=&action=&result=&limit=` | `ActivityEvent[]` | newest first |
| GET | `/settings` | `AppSettings` | **never** includes the token secret |
| PATCH | `/settings` | `AppSettings` | partial update, optional write-only `tokenSecret` |
| POST | `/settings/connection/test` | `ConnectionTestResult` | |
| GET | `/users` | `UserAccount[]` | Administrator only |

Additional backend-only endpoints (not in the TS client yet; add them to the frontend contract only when the user approves):
`POST /auth/login`, `POST /auth/logout`, `GET /auth/me`, `GET /healthz` (process up), `GET /readyz` (DB reachable).

Errors: every non-2xx response has body `{ "code": ApiErrorCode, "message": string }`:

| code | HTTP | When |
|---|---|---|
| `connection_failed` | 502 | Proxmox/Prometheus unreachable, node offline for an action |
| `timeout` | 504 | Upstream exceeded the configured timeout |
| `permission_denied` | 403 | Proxmox 401/403, or the dashboard user's role lacks the right |
| `not_found` | 404 | Unknown node, guest, task |
| `metrics_unavailable` | 503 | Prometheus down and RRD fallback failed or disabled |
| `operation_failed` | 409 | Invalid state (start while running, task already active) or Proxmox rejected the action |
| `unknown` | 500 | Anything else (log it with a request id, never leak internals) |

Any change to field names, units or endpoints needs the user's approval and a matching change in `frontend/src/lib/api/types.ts`.

## 4. Stack

| Concern | Choice |
|---|---|
| Language | Rust stable, edition 2024 |
| HTTP | `axum` 0.8 (path params use `/{param}` syntax), `tower`, `tower-http` (trace, cors, timeout, compression, request-id) |
| Runtime | `tokio` (multi-thread) |
| Serialization | `serde`, `serde_json` |
| Database | PostgreSQL + `sqlx` (postgres, runtime-tokio, tls-rustls, macros, migrate, uuid, chrono or time, json) |
| Upstream HTTP | `reqwest` with `rustls`, `json` |
| Errors | `thiserror` for typed errors; `anyhow` only in `main.rs` and tests |
| Logging | `tracing`, `tracing-subscriber` (JSON in prod, pretty in dev) |
| Config | `dotenvy` + typed struct (or `figment`) |
| Secrets | `secrecy` (`SecretString`), `aes-gcm` for encryption at rest |
| Passwords | `argon2` (Argon2id) |
| Sessions | HttpOnly cookie + `sessions` table (or `tower-sessions` with a Postgres store) |
| Concurrency | `arc-swap` or `tokio::sync::RwLock` for the snapshot cache |
| Tests | `tokio::test`, `wiremock`, `sqlx::test`, `insta` (optional, for JSON snapshots) |

Check current crate versions on crates.io / docs.rs before adding them; do not rely on memory. Prefer fewer dependencies.

## 5. Architecture rules

- **Layers**: `routes` (extract, validate, call service, map to DTO) → `services` (logic) → **ports** (traits) → adapters (`proxmox`, `metrics`, `store`). Handlers never call `reqwest` or SQL directly.
- **Ports** (traits, `async_trait` or native async fn in traits where object safety allows):
  - `ProxmoxApi`: cluster resources, cluster status, node status, guest status/config, network, storage, power actions, task status, RRD data, version.
  - `MetricsProvider`: `cluster`, `node`, `instance`, `network` series for a `TimeRange`.
  - Repositories: `SettingsRepo`, `UserRepo`, `SessionRepo`, `TaskRepo`, `ActivityRepo`.
- `AppState` holds `Arc<dyn ProxmoxApi>`, `Arc<dyn MetricsProvider>`, the `PgPool`, repos, config and the snapshot cache. Tests swap in fakes.
- **Snapshot cache**: a background `poller` task refreshes cluster state every `POLL_INTERVAL_SECS` (default 10s):
  - `GET /cluster/resources` (guests, nodes, storage in one call), `GET /cluster/status`, `GET /nodes/{node}/status` for online nodes, `GET /nodes/{node}/network` (less often, e.g. 60s).
  - Store the result plus the previous sample; compute `netIn`/`netOut` rates from cumulative counters (`(now - prev) / Δt`, clamp negatives to 0 after guest restarts).
  - List endpoints (`/summary`, `/nodes`, `/instances`, `/storage`, `/network/interfaces`) read the snapshot; they do not call Proxmox per request.
  - Detail endpoints may fetch fresh config (`/qemu/{vmid}/config`, `/lxc/{vmid}/config`) on demand with a short TTL cache.
  - Record connection health (last success, latency, last error) for `/connection`.
- All upstream calls have a timeout (`timeoutSec` from settings, default 10s). Map reqwest timeout → `timeout`, connect/DNS/TLS errors → `connection_failed`.
- No `unwrap()`/`expect()` outside `main.rs` startup and tests.
- Graceful shutdown on SIGTERM: stop the poller, finish in-flight requests, close the pool.

## 6. Proxmox integration

### Auth and TLS
- API token header: `Authorization: PVEAPIToken=<user>@<realm>!<tokenid>=<secret>`.
- Recommend a dedicated token with only the privileges needed: `VM.Audit`, `VM.PowerMgmt`, `Sys.Audit`, `Datastore.Audit` (read-only deployments omit `VM.PowerMgmt`).
- TLS: verify by default. Support a custom CA file (`PROXMOX_CA_CERT`) for self-signed clusters. Only when the user sets `verifyTls = false` may certificate verification be disabled, and the server logs a warning at startup and on every config change.
- Base URL from settings (`connection.apiUrl`, e.g. `https://10.10.0.11:8006/api2/json`). Responses are wrapped in `{ "data": ... }`.

### Mapping Proxmox → contract

| Contract | Proxmox source | Notes |
|---|---|---|
| `Instance` list | `GET /cluster/resources?type=vm` | `id` like `qemu/100` or `lxc/200`; fields `vmid, name, node, status, cpu, maxcpu, mem, maxmem, disk, maxdisk, netin, netout, uptime, tags, template` |
| `Instance.type` | resource `type` | `qemu` or `lxc` |
| `Instance.status` | `status` + node state | `running`/`stopped`; `paused` from `qmpstatus` on `/status/current`; `unknown` when the guest's node is offline |
| `Instance.cpu.usage` | `cpu` | already 0..1 of allocated cores; `cores` = `maxcpu` |
| `Instance.tags` | `tags` | semicolon separated string → `Vec<String>` |
| `Instance.disk` | `disk`/`maxdisk` | For QEMU, `disk` is often 0 without the guest agent. If the agent is enabled and running, use `agent/get-fsinfo`; otherwise report what Proxmox gives and tell the user. Do not invent usage. |
| `Instance.ip` | LXC: `/lxc/{vmid}/interfaces`; QEMU: `agent/network-get-interfaces` | Optional; omit when unavailable |
| `InstanceDetail.config` | `/nodes/{node}/{qemu\|lxc}/{vmid}/config` | parse `netN`, `scsiN/virtioN/sataN/ideN/efidisk0`, `rootfs`, `mpN`, `cores`, `sockets`, `memory`, `balloon`, `swap`, `cpu`, `bios`, `machine`, `scsihw`, `ostype`, `onboot`, `protection`, `agent`, `unprivileged`, `features`, `arch`, `description` |
| `ProxmoxNode` | `/cluster/resources?type=node` + `/nodes/{node}/status` + `/cluster/status` | `cpuinfo.model`, `cpuinfo.cpus`, `memory`, `swap`, `rootfs`, `loadavg` (strings → f64), `uptime`, `pveversion`, `kversion`; IP from `/cluster/status` |
| `StoragePool` | `/cluster/resources?type=storage` | `storage, node, plugintype, content, shared, disk, maxdisk, status`; dedupe shared pools to one entry with `node: "*"` |
| `NetworkInterface` | `/nodes/{node}/network` | `iface, type, active, cidr, gateway, bridge_ports, bridge_vlan_aware, mtu, comments`; live rx/tx rates come from node_exporter (section 7), 0 when unavailable |
| `ClusterSummary.health.issues` | derived | node offline (critical), node memory ≥ `memoryWarnPct` (warning), storage ≥ `storageWarnPct` (warning) / ≥ `storageCriticalPct` (critical), storage unavailable |
| `ClusterSummary.trends` | Postgres | compare counts with a stored sample from 24h ago (store one summary sample per hour); 0 when no history |

Keep raw Proxmox structs (`#[derive(Deserialize)]`, lenient: `#[serde(default)]`, numbers that may arrive as strings handled by custom deserializers) separate from contract DTOs. Mapping lives in `proxmox/map.rs` and is unit-tested with fixtures.

### Power actions and tasks (critical)

Flow for `POST /instances/{type}/{vmid}/actions`:
1. Authorize: role Operator or Administrator. Reject when `READ_ONLY=true` with `permission_denied`.
2. Validate against the snapshot: guest exists (`not_found`), node online (`connection_failed`), state allows the action (`start` only when stopped; others only when running) else `operation_failed` 409, no active task for this guest in `tasks` table else `operation_failed` 409.
3. Call Proxmox `POST /nodes/{node}/{qemu|lxc}/{vmid}/status/{start|shutdown|reboot|stop}`. `shutdown` sends `timeout` (default 180s). The response `data` is the **UPID**.
4. Insert a `tasks` row (`status = pending`, user, guest, action, upid, started_at) and an activity event `result = info` ("Reboot requested").
5. Return **202** with the `Task` (`status: "pending"`, `id` = UPID).
6. Spawn a **task watcher** (tokio task, also resumed on startup for unfinished rows) polling `GET /nodes/{node}/tasks/{upid}/status` every ~1s:
   - Proxmox `status: "running"` → our `running`.
   - `status: "stopped"` and `exitstatus: "OK"` → `success`.
   - `status: "stopped"` with any other `exitstatus` → `failed`, `error` = exitstatus plus the last lines of `GET /nodes/{node}/tasks/{upid}/log` (trimmed).
   - Upstream unreachable for longer than the configured deadline → `failed` with a clear message; never `success`.
   On a terminal state: update the row, write an activity event (`success`/`failed`), invalidate the snapshot (trigger an immediate poll).
7. `GET /tasks/{id}` reads the `tasks` row (fast) and returns it. It may refresh from Proxmox if the row is stale.

**Never report `success` before Proxmox reports the task stopped with `exitstatus: "OK"`.** No optimistic state changes in the snapshot.

The only mutating Proxmox endpoints this service may call are the four power actions above. Never call create, delete, destroy, migrate, clone, resize, or config-changing endpoints.

## 7. Metrics

`MetricsProvider` implementations:

1. **Prometheus** (primary): `GET {prometheusUrl}/api/v1/query_range?query=&start=&end=&step=`.
2. **Proxmox RRD** (fallback, `METRICS_RRD_FALLBACK=true`): `/nodes/{node}/rrddata`, `/nodes/{node}/{qemu|lxc}/{vmid}/rrddata?timeframe=hour|day|week&cf=AVERAGE`. Use `hour` for 1h, `day` trimmed to the last 6h/24h, `week` for 7d.

Resolution per range (match the frontend mock):

| range | points | step |
|---|---|---|
| 1h | 60 | 60s |
| 6h | 72 | 300s |
| 24h | 96 | 900s |
| 7d | 84 | 7200s |

PromQL starting points (verify metric names against the deployed exporters before relying on them):

- Guests and nodes via **prometheus-pve-exporter** (labels `id="qemu/100"`, `id="lxc/200"`, `id="node/pve-01"`):
  - CPU ratio: `pve_cpu_usage_ratio{id="qemu/100"} / pve_cpu_usage_limit{id="qemu/100"}`
  - Memory ratio: `pve_memory_usage_bytes{id=...} / pve_memory_size_bytes{id=...}`
  - Network: `rate(pve_network_receive_bytes{id=...}[5m])`, `rate(pve_network_transmit_bytes{id=...}[5m])` (cumulative since guest start)
  - Disk I/O: `rate(pve_disk_read_bytes{id=...}[5m])`, `rate(pve_disk_write_bytes{id=...}[5m])`
  - Disk usage ratio: `pve_disk_usage_bytes{id=...} / pve_disk_size_bytes{id=...}`
- Node interfaces via **node_exporter**: `rate(node_network_receive_bytes_total{instance=~"<node>:9100", device="vmbr0"}[5m])` and `..._transmit_bytes_total`.
- Cluster series: aggregate the node series (CPU weighted by cores, memory summed then divided).

Rules:
- Output `MetricPoint { t (epoch ms), cpu?, memory?, netIn?, netOut?, disk?, diskRead?, diskWrite? }`, sorted by `t`, ratios clamped to 0..1, NaN dropped.
- Merge multiple PromQL results into one point per timestamp.
- No data for the window → `200 []` (frontend shows "No historical metrics").
- Prometheus unreachable and fallback disabled or failed → `503 metrics_unavailable`.
- Live status endpoints must keep working when metrics are down; `/connection` reports `status: "error"` with a message naming Prometheus.
- Cache query results briefly (15–30s keyed by query + range) to protect Prometheus from polling dashboards.

## 8. Persistence (PostgreSQL)

Migrations in `backend/migrations/`, applied with `sqlx migrate run` (and on startup when `AUTO_MIGRATE=true`). Use compile-time checked queries (`sqlx::query!`/`query_as!`) with `cargo sqlx prepare` committed (`.sqlx/`) so CI builds offline.

Tables (minimum):

- `settings`: single row; `data JSONB` (general, connection without secret, monitoring, notifications), `token_secret_ciphertext BYTEA NULL`, `token_secret_nonce BYTEA NULL`, `updated_at`, `updated_by`.
- `users`: `id`, `username` (`name@realm`), `display_name`, `email`, `realm`, `role` (`Administrator|Operator|Viewer`), `password_hash` (Argon2id, NULL for non-local realms), `enabled`, `last_login_at`, `created_at`.
- `sessions`: `id` (random 256-bit, store only its hash), `user_id`, `created_at`, `expires_at`, `ip`, `user_agent`.
- `tasks`: `upid` PK, `vmid`, `guest_type`, `node`, `guest_name`, `action`, `status`, `error`, `user_id`, `started_at`, `finished_at`. Partial unique index on `(guest_type, vmid)` where status in (`pending`,`running`) to enforce one active task per guest.
- `activity_events`: `id UUID`, `ts TIMESTAMPTZ`, `user`, `resource_type`, `resource_id`, `resource_name`, `action`, `result`, `message`. Indexes on `ts DESC`, `(resource_type, resource_id)`, `user`, `action`, `result`. Search uses `ILIKE` (or `pg_trgm` if the table grows).
- `summary_samples`: hourly counts for trend calculation; prune after 30 days.

What writes activity events: power action requested/completed/failed, node online↔offline transitions, Proxmox connection lost/restored, storage crossing thresholds (on transition only, not every poll), settings changes (`config_update`, never including secret values), logins.

Retention: activity 90 days by default (`ACTIVITY_RETENTION_DAYS`), pruned by a daily background job.

## 9. Security

- **Token secret**: preferred source is the environment (`PROXMOX_TOKEN_SECRET`) or a mounted secret file. If it is set through `PATCH /settings` (`tokenSecret`), encrypt with AES-256-GCM using `CALM_MASTER_KEY` (32 bytes, base64, from env) and a random nonce per write. Never return it; `GET /settings` returns `hasTokenSecret: bool` only.
- Wrap secrets in `SecretString`; custom `Debug` impls redact them; never log request bodies of `/settings` or `/auth/login`.
- **Auth**: session cookie `calm_session`: `HttpOnly`, `Secure` (except localhost dev), `SameSite=Lax`, path `/`. Sessions expire (default 12h idle, 7d absolute). Rotate the session id on login. Rate-limit `POST /auth/login` per IP and per username.
- **CSRF**: state-changing routes require a custom header (e.g. `X-Requested-With: calm`) or a double-submit token; reject cross-origin requests by checking `Origin`.
- **RBAC** via an extractor (`RequireRole::Operator`):
  - Viewer: all GET endpoints except `/users`.
  - Operator: + power actions.
  - Administrator: + `PATCH /settings`, `/settings/connection/test`, `/users`.
- **CORS**: only in dev, only for `FRONTEND_ORIGIN`. In production serve the SPA from the same origin (static files or a reverse proxy) so CORS is not needed.
- `READ_ONLY=true` (default in `.env.example`) blocks all power actions with `permission_denied` and the message "This deployment is read-only". The user must turn it off deliberately.
- Development bypass `DEV_AUTH_USER=wira@pve` may auto-login a fixed Administrator **only** when `APP_ENV=development`; refuse to start if it is set in any other environment.
- Validate all path/query input (`vmid` is u32, `type` is `qemu|lxc`, `range` enum, `limit` ≤ 500).

## 10. Configuration

`.env.example` (keep it complete and commented):

```
APP_ENV=development
BIND_ADDR=0.0.0.0:8080
DATABASE_URL=postgres://calm:calm@localhost:5432/calm
AUTO_MIGRATE=true
FRONTEND_ORIGIN=http://localhost:5173
CALM_MASTER_KEY=            # base64 32 bytes: openssl rand -base64 32
PROXMOX_API_URL=https://10.10.0.11:8006/api2/json
PROXMOX_TOKEN_ID=calm@pve!dashboard
PROXMOX_TOKEN_SECRET=       # optional; otherwise set via Settings
PROXMOX_CA_CERT=            # optional path to CA bundle
PROXMOX_VERIFY_TLS=true
PROMETHEUS_URL=http://10.10.0.40:9090
METRICS_RRD_FALLBACK=true
POLL_INTERVAL_SECS=10
UPSTREAM_TIMEOUT_SECS=10
READ_ONLY=true
ACTIVITY_RETENTION_DAYS=90
RUST_LOG=info,calm_backend=debug,tower_http=info
```

Env values seed the `settings` row on first start; afterwards the DB row wins, except the secret, where env (if set) always wins.

## 11. Local development

- `docker compose up -d postgres` (compose file at repo root). Optional services: `prometheus`, `pve-exporter`.
- `cargo run` in `backend/`. Logs show bind address, Proxmox endpoint (no secrets), TLS mode, read-only mode.
- Frontend: set `VITE_API_MODE=http`, `VITE_API_BASE_URL=/api/v1`, and a Vite dev proxy `/api → http://localhost:8080` so cookies work without CORS.
- **Test against a lab**: a nested Proxmox VM or a non-production node. Never point a development build with `READ_ONLY=false` at production.
- Without any Proxmox available, run with the fake adapter (`PROXMOX_FAKE=true`) that serves the same seed data as the frontend mock (`calm-lab`, `pve-01..04`, guests 100–114 and 200–212). This keeps frontend and backend developable independently.

## 12. Testing

- **Mappers**: unit tests from JSON fixtures in `tests/fixtures/proxmox/*.json` and `tests/fixtures/prometheus/*.json` (realistic shape, redacted values). Cover: string numbers, missing fields, paused VM, offline node, shared storage dedupe, LXC vs QEMU config parsing, tags parsing.
- **Rates**: counter deltas, guest restart (counter reset), first sample (no rate yet).
- **Task watcher**: wiremock sequences running → stopped/OK (success), running → stopped/error (failed with log tail), upstream outage (failed, never success), resume after restart.
- **HTTP**: integration tests per route with `sqlx::test` and wiremock: status codes, error body shape, RBAC (Viewer gets 403 on actions), read-only mode, 409 on duplicate active task.
- **Contract**: snapshot-test JSON output (`insta`) and check it type-checks against the frontend: either generate TS with `ts-rs` and diff against `types.ts`, or validate responses against fixtures produced by the frontend mock. Field names and units must match exactly.
- Security tests: `GET /settings` never contains the secret; logs captured in tests never contain it.

## 13. Build stages

1. **Skeleton**: config, tracing, error type, `/healthz`, `/readyz`, DB pool + first migration, CORS (dev), request id, graceful shutdown.
2. **Contract DTOs**: `domain/` types mirroring `types.ts` with serde attributes + snapshot tests.
3. **Fake adapter** (`PROXMOX_FAKE=true`) + all GET routes reading from it → the Svelte app runs fully against the backend.
4. **Proxmox client** (read-only): auth, TLS, raw types, mappers, poller, snapshot cache, `/connection`, `/summary`, nodes, instances, storage, network.
5. **Metrics**: Prometheus provider, RRD fallback, caching, `metrics_unavailable` handling.
6. **Persistence**: settings (with encrypted secret), activity log writers, retention job, summary samples + trends.
7. **Auth + RBAC**: users, Argon2id, sessions, login/logout/me, role extractor, CSRF/origin checks.
8. **Power actions**: validation, Proxmox calls, tasks table, task watcher, activity events, read-only mode.
9. **Hardening**: timeouts everywhere, rate limiting, log redaction review, error messages review, Dockerfile (multi-stage, distroless or debian-slim, non-root), CI (`fmt`, `clippy -D warnings`, tests, `cargo sqlx prepare --check`).

## 14. Definition of done

- `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` pass. `cargo sqlx prepare --check` passes.
- The Svelte frontend with `VITE_API_MODE=http` works on every page against the fake adapter, and against a lab Proxmox for the read-only stages.
- Every error case returns `{ code, message }` with the HTTP status from section 3.
- A power action on a lab guest goes pending → running → success, and a forced failure ends in failed with the Proxmox error; activity log shows both.
- No secret appears in any response, log line, panic message or test snapshot.

## 15. Do not

- Do not change the JSON contract (names, units, enum strings, endpoints) without the user's approval.
- Do not call any Proxmox endpoint that creates, deletes, migrates, clones or reconfigures resources.
- Do not mark a task successful before Proxmox reports `exitstatus: "OK"`.
- Do not disable TLS verification silently or by default.
- Do not store the token secret in plain text, return it, or log it.
- Do not query Proxmox per request for list endpoints; use the snapshot.
- Do not use `unwrap()`/`expect()` in request paths.
- Do not leak internal errors (SQL, upstream bodies with credentials) to clients; log them with the request id instead.
