/**
 * Domain types shared by the UI and every API adapter.
 *
 * These are the contract the future Rust backend (Axum/Actix + Serde) should serialize.
 * Conventions:
 *  - Field names are camelCase (use `#[serde(rename_all = "camelCase")]` on the Rust side).
 *  - Sizes are bytes, rates are bytes per second, durations are seconds.
 *  - Ratios (CPU usage) are 0..1. Timestamps are ISO 8601 strings, except chart points (epoch ms).
 */

export type InstanceType = "qemu" | "lxc";
export type InstanceStatus = "running" | "stopped" | "paused" | "unknown";
export type NodeStatus = "online" | "offline" | "unknown";
export type HealthLevel = "healthy" | "warning" | "critical" | "unknown";
export type TimeRange = "1h" | "6h" | "24h" | "7d";

export interface Usage {
  used: number;
  total: number;
}

export interface CpuUsage {
  /** 0..1 */
  usage: number;
  cores: number;
}

export interface ProxmoxNode {
  name: string;
  status: NodeStatus;
  ip: string;
  cpu: CpuUsage;
  cpuModel: string;
  memory: Usage;
  swap: Usage;
  rootfs: Usage;
  uptime: number;
  loadAvg: [number, number, number];
  pveVersion: string;
  kernel: string;
  runningVms: number;
  totalVms: number;
  runningLxc: number;
  totalLxc: number;
}

export interface Instance {
  vmid: number;
  name: string;
  type: InstanceType;
  node: string;
  status: InstanceStatus;
  cpu: CpuUsage;
  memory: Usage;
  /** Disk for VMs, root filesystem for LXC */
  disk: Usage;
  netIn: number;
  netOut: number;
  uptime: number;
  tags: string[];
  os: string;
  ip?: string;
}

export interface NetworkInterfaceConfig {
  id: string; // net0, net1
  model: string; // virtio, e1000, veth
  bridge: string;
  mac: string;
  ip?: string;
  vlanTag?: number;
  firewall: boolean;
}

export interface DiskConfig {
  id: string; // scsi0, rootfs, mp0
  storage: string;
  size: number;
  format?: string;
  mountPoint?: string;
  cache?: string;
  ssd?: boolean;
}

export interface InstanceConfig {
  cores: number;
  sockets: number;
  memoryMb: number;
  swapMb?: number; // lxc
  balloonMb?: number; // qemu
  cpuType?: string; // qemu
  bios?: "seabios" | "ovmf";
  machine?: string;
  scsiController?: string;
  arch?: string; // lxc
  unprivileged?: boolean; // lxc
  features?: string[]; // lxc: nesting, keyctl
  osType: string;
  onBoot: boolean;
  protection: boolean;
  agent?: boolean;
}

export interface InstanceDetail extends Instance {
  config: InstanceConfig;
  networks: NetworkInterfaceConfig[];
  disks: DiskConfig[];
  description?: string;
  /** Omitted when Proxmox does not record it (LXC containers, VMs created before PVE 7). */
  createdAt?: string;
  hasMetrics: boolean;
}

export type StorageType = "dir" | "lvm" | "lvmthin" | "zfspool" | "nfs" | "cephfs" | "rbd" | "pbs";

export interface StoragePool {
  id: string; // storage name, e.g. local-lvm
  node: string; // node name, or "*" for shared storage
  type: StorageType;
  content: string[];
  shared: boolean;
  total: number;
  used: number;
  available: number;
  status: "available" | "unavailable";
}

export interface NetworkInterface {
  id: string; // node:iface
  node: string;
  name: string; // vmbr0, eno1, bond0
  type: "bridge" | "eth" | "bond" | "vlan";
  status: "up" | "down";
  cidr?: string;
  gateway?: string;
  ports?: string[];
  vlanAware?: boolean;
  mtu: number;
  speedMbps?: number;
  rxRate: number;
  txRate: number;
  comment?: string;
}

export type ResourceType = "vm" | "lxc" | "node" | "storage" | "connection" | "system";
export type ActivityResult = "success" | "failed" | "warning" | "info";

export interface ActivityEvent {
  id: string;
  timestamp: string;
  user: string;
  resourceType: ResourceType;
  resourceId: string;
  resourceName: string;
  action: string;
  result: ActivityResult;
  message: string;
}

export interface ActivityQuery {
  search?: string;
  since?: string;
  user?: string;
  resourceType?: ResourceType;
  resourceId?: string;
  action?: string;
  result?: ActivityResult;
  limit?: number;
}

export interface MetricPoint {
  t: number; // epoch ms
  cpu?: number; // 0..1
  memory?: number; // 0..1
  netIn?: number; // bytes/s
  netOut?: number; // bytes/s
  disk?: number; // 0..1 used
  diskRead?: number; // bytes/s
  diskWrite?: number; // bytes/s
}

export interface ClusterSummary {
  clusterName: string;
  nodes: { total: number; online: number };
  vms: { total: number; running: number };
  lxc: { total: number; running: number };
  running: number;
  stopped: number;
  health: { level: HealthLevel; issues: HealthIssue[] };
  cpu: CpuUsage;
  memory: Usage;
  storage: Usage;
  network: { in: number; out: number };
  trends: { running: number; vms: number; lxc: number };
}

export interface HealthIssue {
  id: string;
  level: Exclude<HealthLevel, "healthy" | "unknown">;
  title: string;
  resource: string;
  href?: string;
}

export type PowerAction = "start" | "shutdown" | "reboot" | "stop";
export type TaskStatus = "pending" | "running" | "success" | "failed";

export interface PowerActionRequest {
  type: InstanceType;
  vmid: number;
  node: string;
  action: PowerAction;
}

/** Mirrors a Proxmox task (UPID). The UI only reports success once status === "success". */
export interface Task {
  id: string;
  action: PowerAction;
  target: { type: InstanceType; vmid: number; node: string; name: string };
  status: TaskStatus;
  startedAt: string;
  finishedAt?: string;
  error?: string;
}

export type ConnectionStatus = "healthy" | "error" | "disconnected";

export interface ConnectionState {
  status: ConnectionStatus;
  endpoint: string;
  clusterName: string;
  latencyMs?: number;
  lastCheckedAt: string;
  message?: string;
}

export interface UserAccount {
  id: string;
  name: string;
  email: string;
  realm: "pam" | "pve" | "oidc";
  role: "Administrator" | "Operator" | "Viewer";
  enabled: boolean;
  lastLogin?: string;
}

/** `POST /auth/login` body. The password is sent once and never stored by the browser. */
export interface LoginRequest {
  username: string;
  password: string;
}

export interface AppSettings {
  general: {
    displayName: string;
    landingPage: "overview" | "monitoring" | "vms";
    refreshIntervalSec: number;
    timezone: string;
    dateFormat: "relative" | "absolute";
  };
  connection: {
    apiUrl: string;
    tokenId: string;
    /** The backend never returns the secret. The UI only knows whether one is stored. */
    hasTokenSecret: boolean;
    verifyTls: boolean;
    timeoutSec: number;
  };
  monitoring: {
    prometheusUrl: string;
    scrapeIntervalSec: number;
    nodeExporterPort: number;
    retentionDays: number;
    cpuWarnPct: number;
    memoryWarnPct: number;
    storageWarnPct: number;
    storageCriticalPct: number;
  };
  notifications: {
    email: boolean;
    webhook: boolean;
    webhookUrl: string;
    events: Record<"nodeOffline" | "storageWarning" | "operationFailed" | "connectionLost" | "instanceStateChange", boolean>;
  };
}

/** Write payload for settings. A new secret is write-only and never read back. */
export type SettingsUpdate = {
  [K in keyof AppSettings]?: Partial<AppSettings[K]>;
} & { tokenSecret?: string };

export interface ConnectionTestResult {
  ok: boolean;
  latencyMs?: number;
  version?: string;
  message: string;
}
