import type {
  ActivityEvent,
  ActivityResult,
  AppSettings,
  DiskConfig,
  InstanceDetail,
  InstanceStatus,
  InstanceType,
  NetworkInterface,
  ProxmoxNode,
  ResourceType,
  StoragePool,
  UserAccount,
} from "../types";

/* ------------------------------------------------------------------ */
/* Deterministic pseudo-random helpers so the mock looks stable.       */
/* ------------------------------------------------------------------ */

export function hash(str: string): number {
  let h = 2166136261;
  for (let i = 0; i < str.length; i++) {
    h ^= str.charCodeAt(i);
    h = Math.imul(h, 16777619);
  }
  return h >>> 0;
}

export function rng(seed: number) {
  let a = seed || 1;
  return () => {
    a |= 0;
    a = (a + 0x6d2b79f5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

const GiB = 1024 ** 3;
const MiB = 1024 ** 2;
const TiB = 1024 ** 4;
const HOUR = 3600;
const DAY = 86400;

export const CLUSTER_NAME = "calm-lab";
export const API_ENDPOINT = "https://10.10.0.11:8006/api2/json";

/* ------------------------------------------------------------------ */
/* Nodes                                                               */
/* ------------------------------------------------------------------ */

type NodeSeed = Omit<ProxmoxNode, "runningVms" | "totalVms" | "runningLxc" | "totalLxc" | "uptime"> & { bootAgo: number };

export const nodeSeeds: NodeSeed[] = [
  {
    name: "pve-01", status: "online", ip: "10.10.0.11",
    cpu: { usage: 0.38, cores: 32 }, cpuModel: "AMD EPYC 7313P 16-Core",
    memory: { used: 79 * GiB, total: 128 * GiB }, swap: { used: 0.4 * GiB, total: 8 * GiB }, rootfs: { used: 18 * GiB, total: 94 * GiB },
    loadAvg: [4.12, 3.87, 3.6], pveVersion: "8.3.2", kernel: "6.8.12-5-pve", bootAgo: 41 * DAY + 6 * HOUR,
  },
  {
    name: "pve-02", status: "online", ip: "10.10.0.12",
    cpu: { usage: 0.57, cores: 24 }, cpuModel: "Intel Xeon Silver 4310",
    memory: { used: 85 * GiB, total: 96 * GiB }, swap: { used: 2.1 * GiB, total: 8 * GiB }, rootfs: { used: 22 * GiB, total: 94 * GiB },
    loadAvg: [9.4, 8.9, 8.1], pveVersion: "8.3.2", kernel: "6.8.12-5-pve", bootAgo: 18 * DAY + 2 * HOUR,
  },
  {
    name: "pve-03", status: "online", ip: "10.10.0.13",
    cpu: { usage: 0.24, cores: 16 }, cpuModel: "AMD Ryzen 9 5950X",
    memory: { used: 38 * GiB, total: 64 * GiB }, swap: { used: 0, total: 8 * GiB }, rootfs: { used: 15 * GiB, total: 94 * GiB },
    loadAvg: [2.1, 2.4, 2.2], pveVersion: "8.3.1", kernel: "6.8.12-4-pve", bootAgo: 63 * DAY + 11 * HOUR,
  },
  {
    name: "pve-04", status: "offline", ip: "10.10.0.14",
    cpu: { usage: 0, cores: 16 }, cpuModel: "Intel Core i7-12700",
    memory: { used: 0, total: 64 * GiB }, swap: { used: 0, total: 8 * GiB }, rootfs: { used: 12 * GiB, total: 94 * GiB },
    loadAvg: [0, 0, 0], pveVersion: "8.2.7", kernel: "6.8.8-4-pve", bootAgo: 0,
  },
];

/* ------------------------------------------------------------------ */
/* Instances                                                           */
/* ------------------------------------------------------------------ */

interface InstanceSeed {
  vmid: number;
  name: string;
  type: InstanceType;
  node: string;
  status: InstanceStatus;
  cores: number;
  memGiB: number;
  diskGiB: number;
  os: string;
  tags?: string[];
  cpuLevel?: number; // typical usage 0..1
  memLevel?: number; // typical memory ratio
  diskLevel?: number;
  noMetrics?: boolean;
}

const instanceSeeds: InstanceSeed[] = [
  { vmid: 100, name: "opnsense-fw", type: "qemu", node: "pve-01", status: "running", cores: 2, memGiB: 4, diskGiB: 32, os: "FreeBSD 14 (OPNsense)", tags: ["network", "critical"], cpuLevel: 0.12, memLevel: 0.46 },
  { vmid: 101, name: "k8s-cp-01", type: "qemu", node: "pve-01", status: "running", cores: 4, memGiB: 8, diskGiB: 64, os: "Ubuntu 24.04 LTS", tags: ["k8s"], cpuLevel: 0.22, memLevel: 0.61 },
  { vmid: 102, name: "k8s-worker-01", type: "qemu", node: "pve-01", status: "running", cores: 8, memGiB: 16, diskGiB: 128, os: "Ubuntu 24.04 LTS", tags: ["k8s"], cpuLevel: 0.48, memLevel: 0.72 },
  { vmid: 103, name: "k8s-worker-02", type: "qemu", node: "pve-02", status: "running", cores: 8, memGiB: 16, diskGiB: 128, os: "Ubuntu 24.04 LTS", tags: ["k8s"], cpuLevel: 0.64, memLevel: 0.81 },
  { vmid: 104, name: "k8s-worker-03", type: "qemu", node: "pve-03", status: "running", cores: 8, memGiB: 16, diskGiB: 128, os: "Ubuntu 24.04 LTS", tags: ["k8s"], cpuLevel: 0.36, memLevel: 0.58 },
  { vmid: 105, name: "postgres-primary", type: "qemu", node: "pve-02", status: "running", cores: 4, memGiB: 16, diskGiB: 256, os: "Debian 12", tags: ["database", "critical"], cpuLevel: 0.41, memLevel: 0.86, diskLevel: 0.71 },
  { vmid: 106, name: "postgres-replica", type: "qemu", node: "pve-03", status: "running", cores: 4, memGiB: 16, diskGiB: 256, os: "Debian 12", tags: ["database"], cpuLevel: 0.18, memLevel: 0.74, diskLevel: 0.69 },
  { vmid: 107, name: "gitlab", type: "qemu", node: "pve-01", status: "running", cores: 6, memGiB: 12, diskGiB: 200, os: "Ubuntu 22.04 LTS", tags: ["devtools"], cpuLevel: 0.27, memLevel: 0.79, diskLevel: 0.58 },
  { vmid: 108, name: "win-ad-01", type: "qemu", node: "pve-02", status: "running", cores: 4, memGiB: 8, diskGiB: 80, os: "Windows Server 2022", tags: ["windows", "identity"], cpuLevel: 0.09, memLevel: 0.55 },
  { vmid: 109, name: "win11-lab", type: "qemu", node: "pve-03", status: "stopped", cores: 4, memGiB: 8, diskGiB: 100, os: "Windows 11 Pro", tags: ["windows", "lab"], diskLevel: 0.44 },
  { vmid: 110, name: "ubuntu-dev", type: "qemu", node: "pve-01", status: "running", cores: 4, memGiB: 8, diskGiB: 80, os: "Ubuntu 24.04 LTS", tags: ["devtools"], cpuLevel: 0.15, memLevel: 0.42 },
  { vmid: 111, name: "mail-gateway", type: "qemu", node: "pve-02", status: "stopped", cores: 2, memGiB: 4, diskGiB: 40, os: "Debian 12", tags: ["mail"], diskLevel: 0.31 },
  { vmid: 112, name: "backup-proxy", type: "qemu", node: "pve-04", status: "unknown", cores: 2, memGiB: 4, diskGiB: 40, os: "Debian 12", tags: ["backup"], diskLevel: 0.52 },
  { vmid: 113, name: "tpl-debian12", type: "qemu", node: "pve-03", status: "stopped", cores: 2, memGiB: 2, diskGiB: 20, os: "Debian 12", tags: ["template"], diskLevel: 0.12, noMetrics: true },
  { vmid: 114, name: "truenas-scale", type: "qemu", node: "pve-02", status: "running", cores: 4, memGiB: 32, diskGiB: 32, os: "TrueNAS SCALE 24.10", tags: ["storage"], cpuLevel: 0.11, memLevel: 0.9 },

  { vmid: 200, name: "nginx-proxy", type: "lxc", node: "pve-01", status: "running", cores: 2, memGiB: 1, diskGiB: 8, os: "Debian 12", tags: ["network"], cpuLevel: 0.06, memLevel: 0.33 },
  { vmid: 201, name: "pihole", type: "lxc", node: "pve-03", status: "running", cores: 1, memGiB: 0.5, diskGiB: 4, os: "Debian 12", tags: ["network", "dns"], cpuLevel: 0.03, memLevel: 0.41 },
  { vmid: 202, name: "grafana", type: "lxc", node: "pve-01", status: "running", cores: 2, memGiB: 2, diskGiB: 10, os: "Debian 12", tags: ["monitoring"], cpuLevel: 0.08, memLevel: 0.37 },
  { vmid: 203, name: "prometheus", type: "lxc", node: "pve-02", status: "running", cores: 2, memGiB: 4, diskGiB: 50, os: "Debian 12", tags: ["monitoring"], cpuLevel: 0.19, memLevel: 0.68, diskLevel: 0.83 },
  { vmid: 204, name: "uptime-kuma", type: "lxc", node: "pve-03", status: "running", cores: 1, memGiB: 0.5, diskGiB: 4, os: "Alpine 3.20", tags: ["monitoring"], cpuLevel: 0.04, memLevel: 0.52 },
  { vmid: 205, name: "redis-cache", type: "lxc", node: "pve-02", status: "running", cores: 2, memGiB: 2, diskGiB: 8, os: "Alpine 3.20", tags: ["database"], cpuLevel: 0.07, memLevel: 0.63 },
  { vmid: 206, name: "minio", type: "lxc", node: "pve-01", status: "running", cores: 2, memGiB: 4, diskGiB: 500, os: "Debian 12", tags: ["storage"], cpuLevel: 0.1, memLevel: 0.48, diskLevel: 0.62 },
  { vmid: 207, name: "vaultwarden", type: "lxc", node: "pve-03", status: "running", cores: 1, memGiB: 0.5, diskGiB: 4, os: "Debian 12", tags: ["security"], cpuLevel: 0.02, memLevel: 0.29 },
  { vmid: 208, name: "jellyfin", type: "lxc", node: "pve-02", status: "stopped", cores: 4, memGiB: 4, diskGiB: 16, os: "Ubuntu 24.04 LTS", tags: ["media"], diskLevel: 0.47 },
  { vmid: 209, name: "wireguard", type: "lxc", node: "pve-01", status: "running", cores: 1, memGiB: 0.25, diskGiB: 2, os: "Alpine 3.20", tags: ["network", "vpn"], cpuLevel: 0.02, memLevel: 0.22 },
  { vmid: 210, name: "docs-wiki", type: "lxc", node: "pve-03", status: "stopped", cores: 1, memGiB: 1, diskGiB: 8, os: "Debian 12", tags: ["devtools"], diskLevel: 0.36 },
  { vmid: 211, name: "ci-cache", type: "lxc", node: "pve-04", status: "unknown", cores: 2, memGiB: 2, diskGiB: 20, os: "Debian 12", tags: ["devtools"], diskLevel: 0.57 },
  { vmid: 212, name: "home-assistant", type: "lxc", node: "pve-01", status: "running", cores: 2, memGiB: 2, diskGiB: 16, os: "Debian 12", tags: ["iot"], cpuLevel: 0.05, memLevel: 0.44 },
];

function storageFor(seed: InstanceSeed): string {
  if (seed.node === "pve-02") return seed.type === "lxc" ? "local-zfs" : "ceph-rbd";
  if (seed.tags?.includes("k8s") || seed.tags?.includes("database")) return "ceph-rbd";
  return "local-lvm";
}

function macFor(vmid: number, i: number): string {
  const r = rng(vmid * 31 + i);
  const b = () => Math.floor(r() * 256).toString(16).padStart(2, "0").toUpperCase();
  return `BC:24:11:${b()}:${b()}:${b()}`;
}

/** Mutable state record used by the mock client. `bootAt` drives uptime. */
export interface MockInstance extends Omit<InstanceDetail, "uptime" | "cpu" | "memory" | "disk" | "netIn" | "netOut"> {
  cores: number;
  memTotal: number;
  diskTotal: number;
  cpuLevel: number;
  memLevel: number;
  diskLevel: number;
  bootAt: number | null;
}

export function buildInstances(now: number): MockInstance[] {
  return instanceSeeds.map((s) => {
    const r = rng(hash(s.name));
    const isLxc = s.type === "lxc";
    const ipSuffix = s.vmid - (isLxc ? 150 : 50);
    const disks: DiskConfig[] = isLxc
      ? [
          { id: "rootfs", storage: storageFor(s), size: Math.min(s.diskGiB, 32) * GiB, mountPoint: "/" },
          ...(s.diskGiB > 32 ? [{ id: "mp0", storage: "ceph-rbd", size: (s.diskGiB - 32) * GiB, mountPoint: "/data" } as DiskConfig] : []),
        ]
      : [
          ...(s.os.startsWith("Windows") ? [{ id: "efidisk0", storage: storageFor(s), size: 4 * MiB, format: "raw" } as DiskConfig] : []),
          { id: "scsi0", storage: storageFor(s), size: s.diskGiB * GiB, format: "raw", cache: "none", ssd: true },
        ];
    const networks = [
      {
        id: "net0", model: isLxc ? "veth" : "virtio", bridge: "vmbr0", mac: macFor(s.vmid, 0),
        ip: `10.10.0.${ipSuffix}/24`, firewall: true,
        ...(s.tags?.includes("iot") ? { vlanTag: 30 } : {}),
      },
      ...(s.tags?.includes("database") || s.tags?.includes("storage")
        ? [{ id: "net1", model: isLxc ? "veth" : "virtio", bridge: "vmbr1", mac: macFor(s.vmid, 1), ip: `10.20.0.${ipSuffix}/24`, firewall: false }]
        : []),
    ];
    const bootAgo = s.status === "running" ? Math.floor((0.1 + r() * 50) * DAY) : 0;
    return {
      vmid: s.vmid,
      name: s.name,
      type: s.type,
      node: s.node,
      status: s.status,
      tags: s.tags ?? [],
      os: s.os,
      ip: networks[0].ip?.split("/")[0],
      cores: s.cores,
      memTotal: s.memGiB * GiB,
      diskTotal: s.diskGiB * GiB,
      cpuLevel: s.cpuLevel ?? 0.1,
      memLevel: s.memLevel ?? 0.4,
      diskLevel: s.diskLevel ?? 0.2 + r() * 0.4,
      bootAt: s.status === "running" ? now - bootAgo * 1000 : null,
      hasMetrics: !s.noMetrics,
      createdAt: new Date(now - (90 + Math.floor(r() * 400)) * DAY * 1000).toISOString(),
      description: s.tags?.includes("template") ? "Cloud-init ready Debian 12 template." : undefined,
      config: isLxc
        ? {
            cores: s.cores, sockets: 1, memoryMb: s.memGiB * 1024, swapMb: 512, arch: "amd64",
            unprivileged: !s.tags?.includes("storage"), features: s.tags?.includes("devtools") ? ["nesting", "keyctl"] : ["nesting"],
            osType: s.os.split(" ")[0].toLowerCase(), onBoot: s.status === "running", protection: !!s.tags?.includes("critical"),
          }
        : {
            cores: s.cores, sockets: 1, memoryMb: s.memGiB * 1024, balloonMb: s.memGiB >= 8 ? (s.memGiB / 2) * 1024 : undefined,
            cpuType: "x86-64-v2-AES", bios: s.os.startsWith("Windows") ? "ovmf" : "seabios", machine: "q35",
            scsiController: "virtio-scsi-single", osType: s.os.startsWith("Windows") ? "win11" : "l26",
            onBoot: s.status === "running", protection: !!s.tags?.includes("critical"), agent: true,
          },
      networks,
      disks,
    };
  });
}

/* ------------------------------------------------------------------ */
/* Storage                                                             */
/* ------------------------------------------------------------------ */

export const storageSeeds: StoragePool[] = [
  { id: "local", node: "pve-01", type: "dir", content: ["iso", "vztmpl", "backup"], shared: false, total: 94 * GiB, used: 38 * GiB, available: 56 * GiB, status: "available" },
  { id: "local-lvm", node: "pve-01", type: "lvmthin", content: ["images", "rootdir"], shared: false, total: 850 * GiB, used: 612 * GiB, available: 238 * GiB, status: "available" },
  { id: "local", node: "pve-02", type: "dir", content: ["iso", "vztmpl", "backup"], shared: false, total: 94 * GiB, used: 44 * GiB, available: 50 * GiB, status: "available" },
  { id: "local-zfs", node: "pve-02", type: "zfspool", content: ["images", "rootdir"], shared: false, total: 1.8 * TiB, used: 1.72 * TiB, available: 0.08 * TiB, status: "available" },
  { id: "local", node: "pve-03", type: "dir", content: ["iso", "vztmpl", "backup"], shared: false, total: 94 * GiB, used: 31 * GiB, available: 63 * GiB, status: "available" },
  { id: "local-lvm", node: "pve-03", type: "lvmthin", content: ["images", "rootdir"], shared: false, total: 450 * GiB, used: 391 * GiB, available: 59 * GiB, status: "available" },
  { id: "local", node: "pve-04", type: "dir", content: ["iso", "vztmpl", "backup"], shared: false, total: 94 * GiB, used: 12 * GiB, available: 82 * GiB, status: "unavailable" },
  { id: "ceph-rbd", node: "*", type: "rbd", content: ["images", "rootdir"], shared: true, total: 6 * TiB, used: 3.1 * TiB, available: 2.9 * TiB, status: "available" },
  { id: "nas-backup", node: "*", type: "nfs", content: ["backup", "iso"], shared: true, total: 8 * TiB, used: 5.2 * TiB, available: 2.8 * TiB, status: "available" },
  { id: "pbs-main", node: "*", type: "pbs", content: ["backup"], shared: true, total: 4 * TiB, used: 2.9 * TiB, available: 1.1 * TiB, status: "available" },
];

/* ------------------------------------------------------------------ */
/* Network                                                             */
/* ------------------------------------------------------------------ */

export function buildInterfaces(): NetworkInterface[] {
  const out: NetworkInterface[] = [];
  nodeSeeds.forEach((n, idx) => {
    const online = n.status === "online";
    const octet = 11 + idx;
    const r = rng(hash(n.name + "net"));
    const rate = (base: number) => (online ? Math.round(base * (0.6 + r() * 0.8)) : 0);
    const st = online ? "up" : "down";
    out.push(
      { id: `${n.name}:eno1`, node: n.name, name: "eno1", type: "eth", status: st, mtu: 1500, speedMbps: 10000, rxRate: rate(38e6), txRate: rate(21e6) },
      { id: `${n.name}:eno2`, node: n.name, name: "eno2", type: "eth", status: st, mtu: 9000, speedMbps: 25000, rxRate: rate(64e6), txRate: rate(58e6) },
      { id: `${n.name}:vmbr0`, node: n.name, name: "vmbr0", type: "bridge", status: st, cidr: `10.10.0.${octet}/24`, gateway: "10.10.0.1", ports: ["eno1"], vlanAware: true, mtu: 1500, rxRate: rate(36e6), txRate: rate(20e6), comment: "LAN / guest traffic" },
      { id: `${n.name}:vmbr1`, node: n.name, name: "vmbr1", type: "bridge", status: st, cidr: `10.20.0.${octet}/24`, ports: ["eno2"], vlanAware: false, mtu: 9000, rxRate: rate(62e6), txRate: rate(57e6), comment: "Storage / Ceph" },
    );
    if (n.name === "pve-01") {
      out.push({ id: "pve-01:vmbr0.30", node: n.name, name: "vmbr0.30", type: "vlan", status: "up", cidr: "10.30.0.11/24", mtu: 1500, rxRate: rate(1.2e6), txRate: rate(0.8e6), comment: "IoT VLAN" });
    }
  });
  return out;
}

/* ------------------------------------------------------------------ */
/* Activity                                                            */
/* ------------------------------------------------------------------ */

const USERS = ["root@pam", "wira@pve", "ops-bot@pve", "dewi@pve"];

export function buildActivity(now: number, instances: MockInstance[]): ActivityEvent[] {
  const events: ActivityEvent[] = [];
  const add = (minsAgo: number, e: Omit<ActivityEvent, "id" | "timestamp">) =>
    events.push({ ...e, id: `evt-${events.length + 1}`, timestamp: new Date(now - minsAgo * 60_000).toISOString() });

  // Hand-written recent events that tell the current story.
  add(4, { user: "wira@pve", resourceType: "vm", resourceId: "110", resourceName: "ubuntu-dev", action: "start", result: "success", message: "VM 110 started on pve-01" });
  add(17, { user: "ops-bot@pve", resourceType: "lxc", resourceId: "208", resourceName: "jellyfin", action: "shutdown", result: "success", message: "Container 208 shut down gracefully" });
  add(38, { user: "system", resourceType: "storage", resourceId: "pve-02/local-zfs", resourceName: "local-zfs", action: "storage_warning", result: "warning", message: "local-zfs on pve-02 is 95% full" });
  add(52, { user: "wira@pve", resourceType: "vm", resourceId: "111", resourceName: "mail-gateway", action: "reboot", result: "failed", message: "TASK ERROR: VM 111 qmp command 'guest-shutdown' failed - got timeout" });
  add(74, { user: "system", resourceType: "node", resourceId: "pve-04", resourceName: "pve-04", action: "node_offline", result: "failed", message: "Node pve-04 stopped responding (corosync link down)" });
  add(76, { user: "system", resourceType: "connection", resourceId: "pve-04", resourceName: "pve-04 API", action: "connection_lost", result: "failed", message: "Lost connection to pve-04:8006" });
  add(130, { user: "dewi@pve", resourceType: "lxc", resourceId: "203", resourceName: "prometheus", action: "reboot", result: "success", message: "Container 203 rebooted" });
  add(190, { user: "system", resourceType: "storage", resourceId: "pve-03/local-lvm", resourceName: "local-lvm", action: "storage_warning", result: "warning", message: "local-lvm on pve-03 is 87% full" });
  add(260, { user: "root@pam", resourceType: "system", resourceId: "settings", resourceName: "Monitoring", action: "config_update", result: "info", message: "Scrape interval changed to 15s" });

  // Background history for the activity log.
  const r = rng(424242);
  const actions: Array<{ action: string; verb: string }> = [
    { action: "start", verb: "started" },
    { action: "shutdown", verb: "shut down" },
    { action: "reboot", verb: "rebooted" },
    { action: "stop", verb: "stopped" },
    { action: "backup", verb: "backed up" },
  ];
  let minutes = 300;
  for (let i = 0; i < 70; i++) {
    minutes += 40 + Math.floor(r() * 220);
    const inst = instances[Math.floor(r() * instances.length)];
    const a = actions[Math.floor(r() * actions.length)];
    const failed = r() < 0.08;
    const kind = inst.type === "lxc" ? "Container" : "VM";
    const result: ActivityResult = failed ? "failed" : "success";
    add(minutes, {
      user: a.action === "backup" ? "ops-bot@pve" : USERS[Math.floor(r() * USERS.length)],
      resourceType: (inst.type === "lxc" ? "lxc" : "vm") as ResourceType,
      resourceId: String(inst.vmid),
      resourceName: inst.name,
      action: a.action,
      result,
      message: failed ? `TASK ERROR: ${kind} ${inst.vmid} ${a.action} failed - lock timeout` : `${kind} ${inst.vmid} ${a.verb}`,
    });
  }
  return events;
}

/* ------------------------------------------------------------------ */
/* Settings & users                                                    */
/* ------------------------------------------------------------------ */

export const defaultSettings: AppSettings = {
  general: { displayName: "Calm Lab", landingPage: "overview", refreshIntervalSec: 15, timezone: "Asia/Makassar", dateFormat: "relative" },
  connection: { apiUrl: API_ENDPOINT, tokenId: "calm@pve!dashboard", hasTokenSecret: true, verifyTls: true, timeoutSec: 10 },
  monitoring: {
    prometheusUrl: "http://10.10.0.40:9090", scrapeIntervalSec: 15, nodeExporterPort: 9100, retentionDays: 30,
    cpuWarnPct: 85, memoryWarnPct: 85, storageWarnPct: 85, storageCriticalPct: 95,
  },
  notifications: {
    email: true, webhook: false, webhookUrl: "",
    events: { nodeOffline: true, storageWarning: true, operationFailed: true, connectionLost: true, instanceStateChange: false },
  },
};

export function buildUsers(now: number): UserAccount[] {
  const ago = (m: number) => new Date(now - m * 60_000).toISOString();
  return [
    { id: "root@pam", name: "Root", email: "root@calm-lab.local", realm: "pam", role: "Administrator", enabled: true, lastLogin: ago(260) },
    { id: "wira@pve", name: "Made Wira", email: "wira@calm-lab.local", realm: "pve", role: "Administrator", enabled: true, lastLogin: ago(3) },
    { id: "dewi@pve", name: "Dewi Lestari", email: "dewi@calm-lab.local", realm: "pve", role: "Operator", enabled: true, lastLogin: ago(140) },
    { id: "ops-bot@pve", name: "Ops automation", email: "ops-bot@calm-lab.local", realm: "pve", role: "Operator", enabled: true, lastLogin: ago(17) },
    { id: "intern@pve", name: "Guest intern", email: "intern@calm-lab.local", realm: "pve", role: "Viewer", enabled: false, lastLogin: ago(60 * 24 * 21) },
  ];
}
