import type { InfraApi, InstanceFilter } from "../client";
import { ApiError } from "../errors";
import type {
  ActivityEvent,
  ActivityQuery,
  AppSettings,
  ClusterSummary,
  ConnectionState,
  HealthIssue,
  Instance,
  InstanceDetail,
  PowerActionRequest,
  ProxmoxNode,
  SettingsUpdate,
  StoragePool,
  Task,
  TimeRange,
} from "../types";
import {
  API_ENDPOINT,
  CLUSTER_NAME,
  buildActivity,
  buildInstances,
  buildInterfaces,
  buildUsers,
  defaultSettings,
  hash,
  nodeSeeds,
  rng,
  storageSeeds,
  type MockInstance,
} from "./data";
import { generateSeries } from "./metrics";

/* ------------------------------------------------------------------ */
/* Prototype scenario controls (mock mode only)                        */
/* ------------------------------------------------------------------ */

export type MockScenario = "healthy" | "slow" | "empty" | "disconnected" | "timeout" | "metrics-unavailable" | "restricted";

export const SCENARIOS: Array<{ id: MockScenario; label: string; hint: string }> = [
  { id: "healthy", label: "Healthy", hint: "Normal latency, full data" },
  { id: "slow", label: "Slow API", hint: "3s responses, shows skeletons" },
  { id: "empty", label: "Empty cluster", hint: "No instances, logs or metrics" },
  { id: "disconnected", label: "Proxmox disconnected", hint: "Connection failure everywhere" },
  { id: "timeout", label: "API timeout", hint: "Requests time out" },
  { id: "metrics-unavailable", label: "Metrics unavailable", hint: "Prometheus unreachable" },
  { id: "restricted", label: "Permission denied", hint: "Read-only token, actions refused" },
];

type Listener = () => void;
const controls = { scenario: "healthy" as MockScenario, failOperations: false };
const listeners = new Set<Listener>();

export const mockControls = {
  get: () => ({ ...controls }),
  set(patch: Partial<typeof controls>) {
    Object.assign(controls, patch);
    listeners.forEach((l) => l());
  },
  subscribe(l: Listener) {
    listeners.add(l);
    return () => listeners.delete(l);
  },
};

/* ------------------------------------------------------------------ */

const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));
const clone = <T,>(v: T): T => structuredClone(v);

export function createMockApi(): InfraApi {
  const now0 = Date.now();
  const instances: MockInstance[] = buildInstances(now0);
  const storage: StoragePool[] = clone(storageSeeds);
  const interfaces = buildInterfaces();
  const activity: ActivityEvent[] = buildActivity(now0, instances);
  const users = buildUsers(now0);
  let settings: AppSettings = clone(defaultSettings);
  const tasks = new Map<string, Task & { plan: { runningAt: number; doneAt: number; fail: boolean } }>();
  const nodeBoot = new Map(nodeSeeds.map((n) => [n.name, n.status === "online" ? now0 - n.bootAgo * 1000 : null]));

  type Kind = "data" | "metrics" | "action" | "admin";

  /** Simulated network + scenario gate for every call. */
  async function gate(kind: Kind) {
    const { scenario } = controls;
    const base = scenario === "slow" ? 2600 : 180;
    await sleep(base + Math.random() * (scenario === "slow" ? 900 : 320));
    if (scenario === "disconnected") throw new ApiError("connection_failed", `Unable to reach Proxmox VE at ${API_ENDPOINT}.`);
    if (scenario === "timeout") {
      await sleep(1800);
      throw new ApiError("timeout", "The Proxmox API did not respond within 10 seconds.");
    }
    if (scenario === "metrics-unavailable" && kind === "metrics")
      throw new ApiError("metrics_unavailable", "Prometheus at http://10.10.0.40:9090 is unreachable.");
    if (scenario === "restricted" && (kind === "action" || kind === "admin"))
      throw new ApiError("permission_denied", "API token calm@pve!dashboard lacks VM.PowerMgmt / Sys.Audit privileges.", 403);
  }

  const isEmpty = () => controls.scenario === "empty";
  const jitter = (key: string, v: number, spread = 0.12) => {
    const r = rng(hash(key) ^ Math.floor(Date.now() / 5000));
    return Math.max(0, v * (1 + (r() - 0.5) * spread * 2));
  };

  function toInstance(m: MockInstance): Instance {
    const running = m.status === "running";
    const r = rng(hash(m.name + "net"));
    const netBase = m.tags.includes("storage") || m.tags.includes("database") ? 9e6 : m.tags.includes("network") ? 4e6 : 6e5;
    return {
      vmid: m.vmid,
      name: m.name,
      type: m.type,
      node: m.node,
      status: m.status,
      tags: m.tags,
      os: m.os,
      ip: m.ip,
      cpu: { usage: running ? Math.min(0.99, jitter(m.name + "c", m.cpuLevel, 0.25)) : 0, cores: m.cores },
      memory: { used: running ? Math.min(m.memTotal, jitter(m.name + "m", m.memLevel * m.memTotal, 0.03)) : 0, total: m.memTotal },
      disk: { used: m.diskLevel * m.diskTotal, total: m.diskTotal },
      netIn: running ? jitter(m.name + "i", netBase * (0.5 + r())) : 0,
      netOut: running ? jitter(m.name + "o", netBase * 0.6 * (0.5 + r())) : 0,
      uptime: running && m.bootAt ? Math.floor((Date.now() - m.bootAt) / 1000) : 0,
    };
  }

  function toNode(seedName: string): ProxmoxNode {
    const seed = nodeSeeds.find((n) => n.name === seedName)!;
    const guests = instances.filter((i) => i.node === seed.name);
    const online = seed.status === "online";
    const boot = nodeBoot.get(seed.name);
    const { bootAgo: _ignored, ...rest } = seed;
    void _ignored;
    return {
      ...clone(rest),
      cpu: { usage: online ? Math.min(0.99, jitter(seed.name + "cpu", seed.cpu.usage, 0.15)) : 0, cores: seed.cpu.cores },
      memory: { used: online ? jitter(seed.name + "mem", seed.memory.used, 0.01) : 0, total: seed.memory.total },
      uptime: online && boot ? Math.floor((Date.now() - boot) / 1000) : 0,
      totalVms: guests.filter((g) => g.type === "qemu").length,
      runningVms: guests.filter((g) => g.type === "qemu" && g.status === "running").length,
      totalLxc: guests.filter((g) => g.type === "lxc").length,
      runningLxc: guests.filter((g) => g.type === "lxc" && g.status === "running").length,
    };
  }

  function healthIssues(nodes: ProxmoxNode[]): HealthIssue[] {
    const issues: HealthIssue[] = [];
    for (const n of nodes) {
      if (n.status !== "online") issues.push({ id: `node-${n.name}`, level: "critical", title: "Node offline", resource: n.name, href: `/nodes/${n.name}` });
      else if (n.memory.used / n.memory.total >= settings.monitoring.memoryWarnPct / 100)
        issues.push({ id: `mem-${n.name}`, level: "warning", title: "High memory pressure", resource: n.name, href: `/nodes/${n.name}` });
    }
    for (const s of storage) {
      const pct = (s.used / s.total) * 100;
      const where = s.shared ? s.id : `${s.node}/${s.id}`;
      if (s.status === "unavailable") continue;
      if (pct >= settings.monitoring.storageCriticalPct) issues.push({ id: `st-${where}`, level: "critical", title: "Storage almost full", resource: where, href: "/storage" });
      else if (pct >= settings.monitoring.storageWarnPct) issues.push({ id: `st-${where}`, level: "warning", title: "Storage above threshold", resource: where, href: "/storage" });
    }
    return issues;
  }

  function findInstance(type: string, vmid: number): MockInstance {
    const m = instances.find((i) => i.type === type && i.vmid === vmid);
    if (!m || isEmpty()) throw new ApiError("not_found", `${type === "lxc" ? "Container" : "VM"} ${vmid} does not exist.`, 404);
    return m;
  }

  function advanceTask(id: string): Task {
    const t = tasks.get(id);
    if (!t) throw new ApiError("not_found", `Task ${id} not found`, 404);
    const now = Date.now();
    if (t.status === "pending" && now >= t.plan.runningAt) t.status = "running";
    if (t.status === "running" && now >= t.plan.doneAt) {
      const inst = instances.find((i) => i.vmid === t.target.vmid)!;
      const kind = inst.type === "lxc" ? "Container" : "VM";
      t.finishedAt = new Date(now).toISOString();
      if (t.plan.fail) {
        t.status = "failed";
        t.error = `TASK ERROR: ${kind} ${inst.vmid} ${t.action} failed - can't lock file '/var/lock/qemu-server/lock-${inst.vmid}.conf' - got timeout`;
      } else {
        t.status = "success";
        if (t.action === "start" || t.action === "reboot") {
          inst.status = "running";
          inst.bootAt = now;
        } else {
          inst.status = "stopped";
          inst.bootAt = null;
        }
      }
      activity.unshift({
        id: `evt-live-${id}`,
        timestamp: t.finishedAt,
        user: "wira@pve",
        resourceType: inst.type === "lxc" ? "lxc" : "vm",
        resourceId: String(inst.vmid),
        resourceName: inst.name,
        action: t.action,
        result: t.status === "success" ? "success" : "failed",
        message: t.status === "success" ? `${kind} ${inst.vmid} ${t.action} completed (mock)` : t.error!,
      });
    }
    const { plan: _plan, ...task } = t;
    void _plan;
    return clone(task);
  }

  return {
    mode: "mock",

    async getConnection(): Promise<ConnectionState> {
      await sleep(controls.scenario === "slow" ? 1200 : 120);
      const base = { endpoint: API_ENDPOINT, clusterName: CLUSTER_NAME, lastCheckedAt: new Date().toISOString() };
      switch (controls.scenario) {
        case "disconnected":
          return { ...base, status: "disconnected", message: "Connection refused (ECONNREFUSED). Retrying every 15s." };
        case "timeout":
          return { ...base, status: "error", latencyMs: 10000, message: "API requests are timing out." };
        case "metrics-unavailable":
          return { ...base, status: "error", latencyMs: 31, message: "Proxmox reachable, but Prometheus is not responding." };
        default:
          return { ...base, status: "healthy", latencyMs: Math.round(jitter("lat", controls.scenario === "slow" ? 2800 : 24, 0.3)) };
      }
    },

    async getSummary(): Promise<ClusterSummary> {
      await gate("data");
      const nodes = nodeSeeds.map((n) => toNode(n.name));
      const list = isEmpty() ? [] : instances.map(toInstance);
      const online = nodes.filter((n) => n.status === "online");
      const vms = list.filter((i) => i.type === "qemu");
      const lxc = list.filter((i) => i.type === "lxc");
      const running = list.filter((i) => i.status === "running").length;
      const cores = online.reduce((a, n) => a + n.cpu.cores, 0);
      const pools = storage.filter((s) => s.status === "available");
      const issues = isEmpty() ? [] : healthIssues(nodes);
      return {
        clusterName: CLUSTER_NAME,
        nodes: { total: nodes.length, online: online.length },
        vms: { total: vms.length, running: vms.filter((v) => v.status === "running").length },
        lxc: { total: lxc.length, running: lxc.filter((v) => v.status === "running").length },
        running,
        stopped: list.filter((i) => i.status === "stopped").length,
        health: {
          level: issues.some((i) => i.level === "critical") ? "critical" : issues.length ? "warning" : "healthy",
          issues,
        },
        cpu: { usage: online.reduce((a, n) => a + n.cpu.usage * n.cpu.cores, 0) / Math.max(1, cores), cores },
        memory: { used: online.reduce((a, n) => a + n.memory.used, 0), total: online.reduce((a, n) => a + n.memory.total, 0) },
        storage: { used: pools.reduce((a, s) => a + s.used, 0), total: pools.reduce((a, s) => a + s.total, 0) },
        network: { in: list.reduce((a, i) => a + i.netIn, 0), out: list.reduce((a, i) => a + i.netOut, 0) },
        trends: isEmpty() ? { running: 0, vms: 0, lxc: 0 } : { running: 2, vms: 1, lxc: 0 },
      };
    },

    async getClusterMetrics(range: TimeRange) {
      await gate("metrics");
      if (isEmpty()) return [];
      return generateSeries("cluster", range, { cpu: 0.4, memory: 0.73, netIn: 4.2e7, netOut: 2.6e7, disk: 0.66, diskIo: 1.1e8 });
    },

    async listNodes() {
      await gate("data");
      return nodeSeeds.map((n) => toNode(n.name));
    },

    async getNode(name: string) {
      await gate("data");
      if (!nodeSeeds.some((n) => n.name === name)) throw new ApiError("not_found", `Node ${name} does not exist.`, 404);
      return toNode(name);
    },

    async getNodeMetrics(name: string, range: TimeRange) {
      await gate("metrics");
      const seed = nodeSeeds.find((n) => n.name === name);
      if (!seed || seed.status !== "online" || isEmpty()) return [];
      return generateSeries(`node-${name}`, range, {
        cpu: seed.cpu.usage, memory: seed.memory.used / seed.memory.total, netIn: 2.4e7, netOut: 1.4e7, disk: seed.rootfs.used / seed.rootfs.total, diskIo: 6e7,
      });
    },

    async listInstances(filter: InstanceFilter = {}) {
      await gate("data");
      if (isEmpty()) return [];
      return instances
        .filter((i) => (!filter.type || i.type === filter.type) && (!filter.node || i.node === filter.node) && (!filter.status || i.status === filter.status))
        .map(toInstance);
    },

    async getInstance(type, vmid): Promise<InstanceDetail> {
      await gate("data");
      const m = findInstance(type, vmid);
      const { cores: _c, memTotal: _m, diskTotal: _d, cpuLevel: _cl, memLevel: _ml, diskLevel: _dl, bootAt: _b, ...detail } = m;
      void [_c, _m, _d, _cl, _ml, _dl, _b];
      return { ...clone(detail), ...toInstance(m) };
    },

    async getInstanceMetrics(type, vmid, range) {
      await gate("metrics");
      const m = findInstance(type, vmid);
      if (!m.hasMetrics || m.status === "unknown") return [];
      const inst = toInstance(m);
      const stoppedRecently = m.status === "stopped" ? Date.now() - 2.5 * 3600_000 : null;
      const series = generateSeries(`inst-${vmid}`, range, {
        cpu: m.cpuLevel || 0.1, memory: m.memLevel || 0.4, netIn: inst.netIn || 8e5, netOut: inst.netOut || 5e5, disk: m.diskLevel, diskIo: 2e7,
        activeSince: m.bootAt && Date.now() - m.bootAt < 7 * 86400_000 ? m.bootAt : null,
      });
      // A stopped guest reports zeros after it went down.
      return stoppedRecently ? series.map((p) => (p.t > stoppedRecently ? { ...p, cpu: 0, memory: 0, netIn: 0, netOut: 0, diskRead: 0, diskWrite: 0 } : p)) : series;
    },

    async listStorage() {
      await gate("data");
      return isEmpty() ? [] : clone(storage);
    },

    async listNetworkInterfaces() {
      await gate("data");
      return clone(interfaces).map((i) => ({ ...i, rxRate: jitter(i.id + "rx", i.rxRate, 0.15), txRate: jitter(i.id + "tx", i.txRate, 0.15) }));
    },

    async getNetworkMetrics(range, interfaceId) {
      await gate("metrics");
      if (isEmpty()) return [];
      const iface = interfaces.find((i) => i.id === interfaceId);
      if (iface && iface.status === "down") return [];
      const eth = interfaces.filter((i) => i.type === "eth");
      const base = iface
        ? { netIn: iface.rxRate || 1e6, netOut: iface.txRate || 1e6 }
        : { netIn: eth.reduce((a, i) => a + i.rxRate, 0), netOut: eth.reduce((a, i) => a + i.txRate, 0) };
      return generateSeries(`net-${interfaceId ?? "all"}`, range, base);
    },

    async listActivity(q: ActivityQuery = {}) {
      await gate("data");
      if (controls.scenario === "restricted") throw new ApiError("permission_denied", "Viewing the audit log requires the Sys.Audit privilege.", 403);
      if (isEmpty()) return [];
      const s = q.search?.toLowerCase();
      return clone(
        activity
          .filter((e) => (!q.since || e.timestamp >= q.since))
          .filter((e) => (!q.user || e.user === q.user))
          .filter((e) => (!q.resourceType || e.resourceType === q.resourceType))
          .filter((e) => (!q.resourceId || e.resourceId === q.resourceId))
          .filter((e) => (!q.action || e.action === q.action))
          .filter((e) => (!q.result || e.result === q.result))
          .filter((e) => !s || `${e.resourceName} ${e.resourceId} ${e.message} ${e.user} ${e.action}`.toLowerCase().includes(s))
          .slice(0, q.limit ?? 500),
      );
    },

    async performPowerAction(req: PowerActionRequest) {
      await gate("action");
      const m = findInstance(req.type, req.vmid);
      if (m.status === "unknown") throw new ApiError("connection_failed", `Node ${m.node} is offline. The operation cannot be sent.`);
      if (req.action === "start" && m.status === "running") throw new ApiError("operation_failed", `${m.name} is already running.`, 409);
      if (req.action !== "start" && m.status !== "running") throw new ApiError("operation_failed", `${m.name} is not running.`, 409);
      const now = Date.now();
      const id = `UPID:${m.node}:${now.toString(16).toUpperCase()}:${req.action === "start" ? "qmstart" : "qm" + req.action}:${m.vmid}:wira@pve:`;
      const duration = req.action === "stop" ? 1200 : req.action === "reboot" ? 3600 : 2600;
      tasks.set(id, {
        id,
        action: req.action,
        target: { type: m.type, vmid: m.vmid, node: m.node, name: m.name },
        status: "pending",
        startedAt: new Date(now).toISOString(),
        plan: { runningAt: now + 700, doneAt: now + 700 + duration, fail: controls.failOperations },
      });
      return advanceTask(id);
    },

    async getTask(id: string) {
      await sleep(120);
      return advanceTask(id);
    },

    async getSettings() {
      await sleep(controls.scenario === "slow" ? 1500 : 200);
      return clone(settings);
    },

    async updateSettings(update: SettingsUpdate) {
      await gate("admin");
      const { tokenSecret, ...rest } = update;
      const next = clone(settings);
      for (const k of Object.keys(rest) as Array<keyof AppSettings>) Object.assign(next[k], rest[k]);
      // The secret is accepted but never stored in or returned by this mock.
      if (tokenSecret) next.connection.hasTokenSecret = true;
      settings = next;
      return clone(settings);
    },

    async testConnection() {
      await sleep(900);
      const sc = controls.scenario;
      if (sc === "disconnected") return { ok: false, message: "Connection refused by 10.10.0.11:8006." };
      if (sc === "timeout") return { ok: false, message: "No response within 10 seconds." };
      if (sc === "restricted") return { ok: true, latencyMs: 27, version: "8.3.2", message: "Connected, but the token is missing VM.PowerMgmt." };
      return { ok: true, latencyMs: 24, version: "8.3.2", message: "Connected to Proxmox VE 8.3.2 (calm-lab, 3 of 4 nodes online)." };
    },

    async listUsers() {
      await gate("admin");
      return clone(users);
    },

    // The prototype is always signed in as the demo administrator.
    async getMe() {
      await sleep(80);
      return clone(users.find((u) => u.id === "wira@pve") ?? users[0]);
    },
    async login() {
      await sleep(300);
      return clone(users.find((u) => u.id === "wira@pve") ?? users[0]);
    },
    async logout() {
      await sleep(100);
    },
  };
}
