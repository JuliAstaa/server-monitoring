# CLAUDE.md: Calm Infrastructure (Svelte frontend)

Instructions for Claude agents working in this repository. Read this file fully before writing code.

## 1. What we are building

**Calm Infrastructure** is a monitoring and management dashboard for Proxmox VE: virtual machines (QEMU/KVM), LXC containers, nodes, storage, network and activity logs.

- Design direction: Soft UI minimalism + modern SaaS dashboard. Calm, clean, data-first. It must not look like a traditional server admin panel.
- Inspiration (principles only, never copy): Linear, Vercel, Raycast, Stripe Dashboard.
- **Current scope: frontend UI/UX prototype only.** Mock data, typed API boundaries, no real backend, no real Proxmox calls.
- The future backend is Rust (Axum or Actix, Tokio, Serde, SQLx, PostgreSQL) with Proxmox VE API + Prometheus + Node Exporter. The frontend must not be coupled to any backend implementation.

## 2. Reference implementation

A finished React prototype exists (`calm-infrastructure-source.zip`, React + Tailwind v4 + Radix + Recharts). It is the **visual and behavioural reference**: same pages, same states, same tokens. Port it to Svelte; do not redesign it.

Port **verbatim** (framework-agnostic TypeScript, no React inside):

| React prototype path | Svelte destination | Notes |
|---|---|---|
| `src/api/types.ts` | `src/lib/api/types.ts` | The JSON contract. Do not rename fields. |
| `src/api/errors.ts` | `src/lib/api/errors.ts` | `ApiError` + codes |
| `src/api/client.ts` | `src/lib/api/client.ts` | `InfraApi` interface + adapter selection |
| `src/api/http-client.ts` | `src/lib/api/http-client.ts` | Endpoint list lives in its header comment |
| `src/api/mock/*` | `src/lib/api/mock/*` | Seed data, metrics generator, scenarios, task lifecycle |
| `src/lib/format.ts` | `src/lib/format.ts` | Bytes, rates, %, uptime, relative time |
| `src/index.css` tokens | `src/app.css` | Merge with shadcn-svelte variables (section 5) |

Translate (React → Svelte): `hooks/queries.ts`, `providers/*`, `components/**`, `pages/**`.

If the zip is not in the repo, ask the user for it before porting. Do not invent a different data model.

## 3. Stack

| Concern | Choice |
|---|---|
| Framework | **SvelteKit** + **Svelte 5 (runes only)**, TypeScript strict |
| Rendering | SPA: `adapter-static` with `fallback: "index.html"`, `export const ssr = false` in root `+layout.ts` |
| Styling | Tailwind CSS v4 (`@tailwindcss/vite`), CSS-first `@theme` |
| Components | **shadcn-svelte** (bits-ui primitives), components copied into `src/lib/components/ui` |
| Icons | `@lucide/svelte` (the Svelte 5 package; not `lucide-svelte`) |
| Charts | shadcn-svelte **Chart** (LayerChart underneath). Use the LayerChart version that `shadcn-svelte add chart` installs; if you install by hand, the stable 1.x line is Svelte 4 only, so use the Svelte 5 line (`layerchart@next` at time of writing) |
| Server state | `@tanstack/svelte-query` **v6** (runes API) |
| Dark mode | `mode-watcher` (as in shadcn-svelte docs) |
| Fonts | Inter (fallback Geist, system-ui) |

Before adding any other dependency, check whether the stack above already covers it. Verify current package names and versions against official docs before installing; do not rely on memory.

## 4. Project structure

```
src/
  app.css                      Tailwind import, tokens (light + dark), base styles
  app.html
  lib/
    api/                       Ported verbatim (section 2). UI never calls fetch() directly.
    queries/
      keys.ts                  Query keys (same shape as React qk)
      index.ts                 createXxxQuery() wrappers around createQuery
    state/
      tasks.svelte.ts          Task tracker (class with $state), polling, toast list
      mock-controls.svelte.ts  Prototype scenario state (mock mode only)
    format.ts
    nav.ts                     Sidebar groups, page titles for breadcrumbs
    components/
      ui/                      shadcn-svelte components (generated, then themed)
      common/                  StatusLabel, StatusDot, UsageBar, UsageCell, StatCard, EmptyState, ErrorState, skeletons, PageHeader, TimeRangeTabs, InstanceTypeBadge
      charts/                  MetricChart, Sparkline, ChartCard
      layout/                  AppShell, Sidebar, Topbar, CommandSearch, ConnectionBanner, ScenarioBanner
      instances/               InstancesPage (shared VM/LXC), InstanceActionsMenu, PowerActionDialog
      infra/                   NodesTable, ActivityList
  routes/
    +layout.svelte             QueryClientProvider, ModeWatcher, Tooltip.Provider, AppShell, TaskToasts
    +layout.ts                 ssr = false, prerender = false
    +page.svelte               Overview
    monitoring/+page.svelte
    vms/+page.svelte           <InstancesPage type="qemu" />
    vms/[vmid]/+page.svelte    <InstanceDetail type="qemu" />
    containers/+page.svelte    <InstancesPage type="lxc" />
    containers/[vmid]/+page.svelte
    nodes/+page.svelte
    nodes/[name]/+page.svelte
    storage/+page.svelte
    network/+page.svelte
    activity/+page.svelte
    settings/+page.svelte      Section via ?section=general|connection|monitoring|users|notifications|appearance|prototype
```

Filters that should be shareable (node, status) live in URL search params, e.g. `/vms?node=pve-01`.

## 5. Design system

### Tokens (exact values)

| Token | Light | Dark | Use |
|---|---|---|---|
| `--background` | `#F5F6F8` | `#0F1115` | App background |
| `--surface` (shadcn `--card`, `--popover`) | `#FFFFFF` | `#161920` | Cards, panels |
| `--surface-muted` | `#F8F9FB` | `#1B1F27` | Subtle fills |
| `--primary` | `#6477E8` | `#7385EE` | Primary actions, active nav |
| `--success` | `#22A06B` | `#34B27C` | Online, healthy, running |
| `--warning` | `#E6A23C` | `#E8AB4C` | Warning |
| `--danger` (shadcn `--destructive`) | `#E15B64` | `#E8707A` | Offline, critical, Stop |
| `--foreground` | `#202633` | `#E6E9EF` | Main text |
| `--muted` (shadcn `--muted-foreground`) | `#8B95A5` | `#8B95A5` | Secondary text |
| `--border` | `#E8EBF0` | `#252A33` | Borders, dividers |
| `--unknown` | `#A3ABB8` | `#6B7383` | Unknown status |
| `--chart-1` | `#6477E8` | `#7385EE` | First series |
| `--chart-2` | `#1F97A8` | `#22AFC0` | Second series (teal) |
| `--chart-grid` | `#EEF0F4` | `#222731` | Grid lines |

Map these onto shadcn-svelte's variable names in `app.css` instead of keeping two parallel systems. Expose them to Tailwind with `@theme inline` so utilities read `bg-background`, `bg-surface`, `text-muted`, `border-border`, `bg-primary`, `text-success`, etc.

`#8B95A5` on white is about 3.0:1 contrast (below WCAG AA for small text). Keep it as specified, but never use it for text under 12px or for anything the user must read to act. Flag it in your summary if an audit is requested.

The chart pair `chart-1`/`chart-2` was validated for color-vision deficiency in both themes. Do not swap in other hues without re-validating.

### Typography

| Role | Size | Weight |
|---|---|---|
| Page title | 26px (24–28) | 600 |
| Section title | 16px | 600 |
| Card title | 14px | 500 |
| Body | 13–14px | 400 |
| Supporting | 12px | 400 |
| Metric value | 28px (24–32) | 600, `tabular-nums` |

All numbers in tables, metrics and axes use `font-variant-numeric: tabular-nums`. Right-align numeric table columns.

### Component styling

- Card radius 14px, button radius 9px, input radius 8px.
- Borders 1px `--border`. Shadows very soft: `0 1px 2px rgb(16 24 40 / .04), 0 1px 3px rgb(16 24 40 / .03)`; popovers slightly stronger.
- No glassmorphism, no heavy gradients, no neumorphism, no decorative illustrations, no accent bars on cards.
- Charts use flat area fills at 5–9% opacity, 2px lines.
- One purposeful motion at most (fade-in 160ms). Respect `prefers-reduced-motion`.

## 6. Layout

- **Sidebar** (244px, collapsed 68px): logo + "Calm Infrastructure" + cluster name; groups GENERAL (Overview, Monitoring), INFRASTRUCTURE (Virtual Machines, LXC Containers, Nodes, Storage, Network), SYSTEM (Activity Logs, Settings). Counts beside VMs/LXC/Nodes. Active item: primary tint background + 3px left indicator + primary icon. Collapsed shows icons with tooltips. Footer: "3 of 4 nodes online" mini card + Collapse toggle. Persist collapsed state in `localStorage` (wrapped in try/catch). Auto-collapse below 1280px. Below 1024px the sidebar becomes an off-canvas drawer.
- **Topbar** (56px, sticky): mobile menu button, breadcrumbs (group › page › instance name), global search button (opens command palette, Ctrl/⌘ K), connection indicator, notifications, user menu.
- **Connection indicator**: dot + label + latency. States: `healthy` (Connected, green dot), `error` (Errors, warning icon), `disconnected` (Disconnected, danger). Dropdown shows cluster, endpoint, latency, last check, message, and in mock mode the prototype scenario switcher.
- **Banners** under the topbar: ConnectionBanner when disconnected (with Retry now); ScenarioBanner when a non-default prototype scenario is active (with Reset).
- Main content max width 1600px, padding 32px desktop, 16px mobile.

## 7. Pages (parity checklist with the React prototype)

**Overview**: header with "Updated Xs ago" + Refresh. Six stat cards: Total nodes (online/offline sub), Virtual machines (trend), LXC containers (trend), Running instances (trend), Stopped instances (unknown count), Infrastructure health (Healthy/Warning/Degraded + expandable issue list linking to resources). Resource utilization with time range (1h/6h/24h/7d): CPU, Memory (sparklines, 0–100% domain), Storage (fullest 3 pools with meters, not a chart), Network (in/out sparkline + legend). Nodes table (name+IP, status, CPU, memory, uptime, guests). Recent activity timeline (7 items) + View all.

**Monitoring**: four large charts (CPU, Memory, Network in/out, Disk I/O read/write) with shared time range; Top consumers (CPU/Memory tabs, top 7 running instances); Active alerts (link to Settings thresholds).

**Virtual Machines / LXC Containers** (one shared component, `type` prop): title, description, Refresh. Stats: Total, Running, Stopped (+unknown), Resource utilization (avg CPU, RAM used of allocated). Toolbar: search (name, ID, tag, IP), node filter, status filter, Clear, "n of m", table/grid toggle. Table columns: VMID/CTID, Name (icon + OS + first tag), Node, Status, CPU, Memory, Disk/Root FS, Uptime, Actions. All columns sortable with `aria-sort`. Whole row navigates to detail; the actions cell stops propagation. Rows with an active task show "Rebooting…" with spinner instead of status.
VM vs LXC: same design language; VM uses `Monitor` icon + primary tint + "VM"; LXC uses `Box` icon + teal (`chart-2`) tint + "LXC"; LXC labels disk as "Root FS".

**Instance detail** (`/vms/[vmid]`, `/containers/[vmid]`): back link; header with icon, name, type badge, status, meta (ID · node link · OS · IP); buttons: stopped → Start (primary); running → Shutdown, Reboot (secondary), Stop (danger outline). Disabled with tooltip reason when a task is active or node/API offline. Warning banner if status is unknown (node offline). Five mini cards: CPU, Memory, Disk/Root FS, Network, Uptime. Performance: CPU, Memory, Network in/out, Disk (tabs Usage / I/O) with time range. Sections: General information, Hardware configuration (VM: sockets×cores, CPU type, memory, balloon, BIOS, machine, SCSI controller, guest agent; LXC: cores, memory, swap, arch, unprivileged, features, OS type), Network interfaces table, Storage configuration table, Recent activity filtered by `resourceId`. Not found → empty state with back button.

**Nodes**: grid of node cards (status, CPU/memory meters, uptime, VMs running/total, LXC running/total) with table toggle. **Node detail**: header, offline banner, five cards (CPU, Memory, Root FS, Load average, Uptime), four charts, instances on node table, node info, storage list for that node + shared pools, links "View VMs/containers" with `?node=`.

**Storage**: stats (Total capacity, Used, Available, Needs attention). Filters: search, node (incl. "Shared only"), type. Table sorted by usage desc: name + content tags, node or "Shared" badge, type label, total/used/available, usage meter + % + warning icon, status (Available/Warning/Critical/Unavailable). Thresholds come from settings (default warn 85%, critical 95%); critical rows get a faint danger tint.

**Network**: stats (incoming, outgoing, interfaces up/total, bridges). Traffic chart with interface selector + time range. Bridges card grouped by bridge name (VLAN aware, MTU, comment, ports, nodes up, live rates). Interfaces table: name+comment, node, type (+speed), status, address/gateway, ports/bridge info, MTU, incoming, outgoing.

**Activity Logs**: filters: search, date range (24h/7d/30d/all), user, resource type, action, result, Clear. Table: timestamp (absolute + relative), user (mono), resource (icon, name, type+ID), action chip, result label, details (single line, truncated with title). Client pagination 15/page. Distinct empty states for "no logs at all" vs "no matches".

**Settings**: left section nav (horizontal scroll on mobile) + one section at a time. Form rows: label + description left, control right. Sticky save bar: "Unsaved changes" / "Saved" / error, Discard, Save changes (pending spinner). Sections:
1. General: display name, landing page, refresh interval, timezone, timestamp format.
2. Proxmox connection: API URL, token ID, **token secret write-only** (masked placeholder + Replace; new value in `type="password"`, `autocomplete="new-password"`, never pre-filled, never echoed), verify TLS, timeout, Test connection with inline result.
3. Monitoring: Prometheus URL, scrape interval, Node Exporter port, retention, CPU/memory/storage warn %, storage critical %.
4. User management: users table (avatar initials, realm, role badge, status, last login); Invite disabled with tooltip.
5. Notifications: email, webhook (+URL), per-event switches.
6. Appearance: Light / Dark / System cards, applied instantly, stored locally.
7. Prototype (mock mode only): scenario cards + "Fail power actions" switch.

## 8. Data layer rules

- Components never import `fetch` or the mock directly. They use `src/lib/queries` wrappers, which call `api` from `src/lib/api/client.ts`.
- svelte-query v6: options are passed as a **function** (`createQuery(() => ({ queryKey, queryFn }))`). Never destructure the returned object; read `query.data`, `query.isLoading` etc. No `$query` store syntax.
- Query keys mirror the React `qk` object (`["instances", filter]`, `["instance", type, id]`, `["metrics", "instance", type, id, range]`...).
- Polling: live status 15s (connection, summary, nodes, instances, interfaces), metrics 60s, activity 30s. Use `placeholderData: keepPreviousData` for metrics and activity so range changes don't flash skeletons.
- Retry: none for `permission_denied`, `not_found`, `connection_failed`, `timeout`; at most one otherwise. No refetch on window focus.
- Errors are always `ApiError` with a code. Map codes to copy in one place (`errorCopy`): connection_failed "Can't reach Proxmox", timeout "The request timed out", permission_denied "Permission denied", not_found "Not found", metrics_unavailable "Metrics unavailable" (warning tone, not danger), operation_failed "Operation failed".
- `VITE_API_MODE=mock|http`, `VITE_API_BASE_URL`. Keep `.env.example` updated.

### Power actions and task lifecycle (critical)

1. User opens the action from menu or header → confirmation dialog.
2. Confirm → `api.performPowerAction()` resolves with a `Task` in **`pending`** state (HTTP 202 later). If it rejects (permission denied, node offline, already running), show the error **inside the dialog** and keep it open.
3. The task tracker polls `api.getTask(id)` every ~700ms until `success` or `failed`, then invalidates `instances`, `instance`, `summary`, `nodes`, `activity`.
4. Toast stack bottom-right: "Rebooting <name>" with Pending → Running copy and a progress line; then "Reboot completed. Confirmed by Proxmox at hh:mm:ss" (auto-dismiss 6s) or "Reboot failed" + error text in mono (stays until dismissed).
5. **Never show success before the backend reports `status: "success"`.** No optimistic status changes.

Dialog copy: Start, Shut down (graceful ACPI / init), Reboot, **Force stop**: danger icon, explicit warning ("Workloads will be interrupted without a graceful shutdown…"), required acknowledgment checkbox, and typing the instance name when it has the `critical` tag. In mock mode every dialog shows: "Prototype: this runs against mock data. No real server is affected."

## 9. Interaction states (every data view must have all four)

- **Loading**: skeletons shaped like the content (stat cards, table rows, chart with faint grid, detail header). No spinners for page loads.
- **Empty**: icon tile + title + one-line help + optional action. Required: No VMs found, No LXC containers found, No activity logs, No available storage, No historical metrics, no filter matches (with Clear filters).
- **Error**: `ErrorState` with code-based icon/title/hint, raw message in mono, Try again.
- **Success/data**.

Status rules: green online/healthy/running, red offline/critical, yellow warning, gray unknown, blue informational. **Never color alone**: always a text label plus a shape (filled dot = active, hollow ring = stopped, triangle = warning, x-circle = critical/offline, question = unknown, spinner = in progress).

Usage meters stay primary until thresholds: warning at 85%, danger at 95% (configurable).

## 10. Charts

- One y-axis per chart. Never dual axes.
- Ratios (CPU, memory, disk usage): domain fixed 0–1, ticks 0/25/50/75/100%. Never auto-zoom percentages.
- Byte rates: start at 0, "nice" ticks in 1024 units (0 / 250 KB/s / 500 KB/s…), axis width wide enough that labels never wrap.
- 2px lines, monotone curve, no dots; active dot r=4 with a surface-colored ring.
- Hover layer always: dashed crosshair + tooltip (time + each series value with a short color line key).
- Legend only for 2+ series; series order fixed: first `chart-1`, second `chart-2` (Incoming/Outgoing, Read/Write).
- Text never uses series colors; it uses text tokens.
- Grid: horizontal only, `--chart-grid`. Axes have no lines or tick marks.
- Charts must be responsive and never overflow their card (`min-w-0` on grid children; set a min height on `Chart.Container`).
- Time range selector: 1h (60×1min), 6h (72×5min), 24h (96×15min), 7d (84×2h).

## 11. Svelte conventions

- Runes only: `$state`, `$derived`, `$effect`, `$props`, `$bindable`. Enable `compilerOptions.runes = true` in `svelte.config.js`. No `export let`, no `$:`, no legacy stores in new code.
- Shared reactive state: classes in `*.svelte.ts` files with `$state` fields, provided via `setContext`/`getContext` (or module singletons for truly global state like the task tracker).
- Use snippets (`{#snippet}` / `{@render}`) instead of slots.
- `$effect` only for side effects (DOM, timers, localStorage). Derive values with `$derived`; never sync state with effects.
- Every `$effect` that starts a timer or listener returns its cleanup function.
- Props typed with an interface; event handlers as props (`onclick`, `onSelect`), not `createEventDispatcher`.
- Keep components small; extract when a file passes ~250 lines.
- Browser APIs (`localStorage`, `matchMedia`) are guarded and wrapped in try/catch.

## 12. Safety and honesty rules

- Do not implement anything that claims to control real servers. Mock power actions only change mock state, and the UI says so.
- Never display, log, or store Proxmox credentials in plain text. The token secret is write-only end to end.
- Do not hardcode real IPs, hostnames, or tokens from the user's environment. Mock data uses `10.10.0.0/24`, cluster `calm-lab`, nodes `pve-01..04`.
- Prototype scenario controls exist only when `api.mode === "mock"`.

## 13. Responsive and accessibility

- Targets: 1920×1080, 1440×900, 1366×768 first; tablet and mobile supported.
- Grids: stat cards 2 → 3 → 6 columns; resource cards 1 → 2 → 4; detail mini cards 2 → 3 → 5 (5 only from `xl`).
- Wide tables scroll horizontally inside their card; the page itself never scrolls sideways at 360px.
- Keyboard: all actions reachable; visible focus ring (`--ring`); dialogs trap focus; command palette supports arrows + Enter + Esc.
- Icon-only buttons have `aria-label`. Meters use `role="meter"` with values. Live regions for toasts (`aria-live="polite"`). Breadcrumb current page has `aria-current="page"`.

## 14. Workflow

Before coding:
1. Inspect the repo: framework, existing config, installed packages. Do not overwrite working config unnecessarily.
2. Confirm the React prototype zip is available as reference.

Build in stages, commit (when asked) after each:
1. **Foundation**: SvelteKit SPA setup, Tailwind v4, shadcn-svelte init, tokens in `app.css` (light + dark), fonts, port `lib/api` + `format.ts`, query client.
2. **Shell**: Sidebar, Topbar, breadcrumbs, command palette, connection indicator, banners, theme.
3. **Shared components**: status labels, meters, stat cards, states, chart wrappers, instance badges.
4. **Overview + Monitoring**.
5. **VMs + LXC** (shared page), actions menu, PowerActionDialog, task tracker + toasts.
6. **Instance detail**, **Nodes + Node detail**.
7. **Storage, Network, Activity Logs, Settings** (incl. Prototype section).
8. **Polish**: responsive pass, dark mode pass, accessibility pass, all scenarios checked.

### Definition of done

- `npm run check` (svelte-check) and `npm run build` pass with zero errors.
- Every route renders without console errors in all 7 prototype scenarios (healthy, slow, empty, disconnected, timeout, metrics unavailable, permission denied) and with "fail power actions" on.
- A full power action cycle shows Pending → Running → Completed, and Failed when forced.
- Screenshots checked at 1920, 1440, 1366 and 390 widths, light and dark.
- No hardcoded colors outside `app.css` except where a token cannot apply.

### Commands

```bash
npm install
npm run dev        # Vite dev server
npm run check      # svelte-check + TypeScript
npm run build      # static SPA in build/
npm run preview
```

## 15. Do not

- Do not build the Rust backend or real Proxmox integration in this task.
- Do not change `types.ts` field names or the endpoint contract without being asked; the backend depends on them.
- Do not add a second component library, a second icon set, or a second chart library.
- Do not use Svelte 4 syntax, `lucide-svelte`, LayerChart 1.x, or svelte-query store syntax.
- Do not add decorative elements that reduce information density, oversized headings, excessive rounding, or extra colors beyond the tokens.
- Do not mark an operation successful before the backend confirms it.
