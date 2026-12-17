import type {
  ActivityEvent,
  ActivityQuery,
  AppSettings,
  ClusterSummary,
  ConnectionState,
  ConnectionTestResult,
  Instance,
  InstanceDetail,
  InstanceStatus,
  InstanceType,
  LoginRequest,
  MetricPoint,
  NetworkInterface,
  PowerActionRequest,
  ProxmoxNode,
  SettingsUpdate,
  StoragePool,
  Task,
  TimeRange,
  UserAccount,
} from "./types";
import { createHttpApi } from "./http-client";
import { createMockApi } from "./mock/mock-client";

export interface InstanceFilter {
  type?: InstanceType;
  node?: string;
  status?: InstanceStatus;
}

/**
 * The only surface the UI talks to. Presentation code never calls fetch() directly.
 * Swap implementations with VITE_API_MODE ("mock" | "http").
 */
export interface InfraApi {
  readonly mode: "mock" | "http";

  getConnection(): Promise<ConnectionState>;
  getSummary(): Promise<ClusterSummary>;
  getClusterMetrics(range: TimeRange): Promise<MetricPoint[]>;

  listNodes(): Promise<ProxmoxNode[]>;
  getNode(name: string): Promise<ProxmoxNode>;
  getNodeMetrics(name: string, range: TimeRange): Promise<MetricPoint[]>;

  listInstances(filter?: InstanceFilter): Promise<Instance[]>;
  getInstance(type: InstanceType, vmid: number): Promise<InstanceDetail>;
  getInstanceMetrics(type: InstanceType, vmid: number, range: TimeRange): Promise<MetricPoint[]>;

  listStorage(): Promise<StoragePool[]>;
  listNetworkInterfaces(): Promise<NetworkInterface[]>;
  getNetworkMetrics(range: TimeRange, interfaceId?: string): Promise<MetricPoint[]>;

  listActivity(query?: ActivityQuery): Promise<ActivityEvent[]>;

  /** Starts an asynchronous Proxmox task. Resolves with the task in "pending" state, never "success". */
  performPowerAction(req: PowerActionRequest): Promise<Task>;
  getTask(id: string): Promise<Task>;

  getSettings(): Promise<AppSettings>;
  updateSettings(update: SettingsUpdate): Promise<AppSettings>;
  testConnection(): Promise<ConnectionTestResult>;
  listUsers(): Promise<UserAccount[]>;

  /** The signed-in user. Rejects with "unauthenticated" when there is no session. */
  getMe(): Promise<UserAccount>;
  /** Starts a session (HttpOnly cookie set by the server). */
  login(req: LoginRequest): Promise<UserAccount>;
  logout(): Promise<void>;
}

const mode = (import.meta.env.VITE_API_MODE ?? "mock") as "mock" | "http";

export const api: InfraApi =
  mode === "http" ? createHttpApi(import.meta.env.VITE_API_BASE_URL ?? "/api/v1") : createMockApi();
