import type { InfraApi, InstanceFilter } from "./client";
import { ApiError, toApiError, type ApiErrorCode } from "./errors";
import type {
  ActivityQuery,
  SettingsUpdate,
  TimeRange,
  InstanceType,
  LoginRequest,
  PowerActionRequest,
} from "./types";

/**
 * HTTP adapter for the future Rust backend. Endpoint contract (all JSON, camelCase):
 *
 *   GET   /connection                              -> ConnectionState
 *   GET   /summary                                 -> ClusterSummary
 *   GET   /metrics/cluster?range=1h                -> MetricPoint[]
 *   GET   /nodes                                   -> ProxmoxNode[]
 *   GET   /nodes/:node                             -> ProxmoxNode
 *   GET   /nodes/:node/metrics?range=              -> MetricPoint[]
 *   GET   /instances?type=&node=&status=           -> Instance[]
 *   GET   /instances/:type/:vmid                   -> InstanceDetail
 *   GET   /instances/:type/:vmid/metrics?range=    -> MetricPoint[]
 *   POST  /instances/:type/:vmid/actions {action}  -> 202 Task (status "pending")
 *   GET   /tasks/:id                               -> Task
 *   GET   /storage                                 -> StoragePool[]
 *   GET   /network/interfaces                      -> NetworkInterface[]
 *   GET   /network/metrics?range=&interface=       -> MetricPoint[]
 *   GET   /activity?search=&since=&user=&...       -> ActivityEvent[]
 *   GET   /settings                                -> AppSettings (never includes secrets)
 *   PATCH /settings                                -> AppSettings
 *   POST  /settings/connection/test                -> ConnectionTestResult
 *   GET   /users                                   -> UserAccount[]
 *   POST  /auth/login {username, password}         -> UserAccount (sets the session cookie)
 *   POST  /auth/logout                             -> 204
 *   GET   /auth/me                                 -> UserAccount
 *
 * Every request carries "X-Requested-With: calm"; the server rejects state-changing requests
 * without it (CSRF guard). No session -> 401 "unauthenticated".
 *
 * Errors: non-2xx with body { code: ApiErrorCode, message: string }.
 * Invalid query/body values return 400 "invalid_request"; an invalid path is 404 "not_found".
 */
export function createHttpApi(baseUrl: string, timeoutMs = 10_000): InfraApi {
  async function request<T>(path: string, init?: RequestInit): Promise<T> {
    const controller = new AbortController();
    const timer = setTimeout(() => controller.abort(), timeoutMs);
    try {
      const res = await fetch(`${baseUrl}${path}`, {
        ...init,
        signal: controller.signal,
        credentials: "include",
        headers: {
          "Content-Type": "application/json",
          "X-Requested-With": "calm",
          ...(init?.headers ?? {}),
        },
      });
      if (!res.ok) {
        const body = (await res.json().catch(() => ({}))) as {
          code?: ApiErrorCode;
          message?: string;
        };
        const code: ApiErrorCode =
          body.code ??
          (res.status === 400
            ? "invalid_request"
            : res.status === 401
              ? "unauthenticated"
              : res.status === 403
              ? "permission_denied"
              : res.status === 404
                ? "not_found"
                : res.status === 504
                  ? "timeout"
                  : "unknown");
        throw new ApiError(code, body.message ?? res.statusText, res.status);
      }
      if (res.status === 204) return undefined as T;
      return (await res.json()) as T;
    } catch (err) {
      throw toApiError(err);
    } finally {
      clearTimeout(timer);
    }
  }

  const qs = (params: Record<string, string | number | undefined>) => {
    const s = new URLSearchParams();
    for (const [k, v] of Object.entries(params))
      if (v !== undefined && v !== "") s.set(k, String(v));
    const out = s.toString();
    return out ? `?${out}` : "";
  };

  return {
    mode: "http",
    getConnection: () => request("/connection"),
    getSummary: () => request("/summary"),
    getClusterMetrics: (range: TimeRange) =>
      request(`/metrics/cluster${qs({ range })}`),
    listNodes: () => request("/nodes"),
    getNode: (name: string) => request(`/nodes/${encodeURIComponent(name)}`),
    getNodeMetrics: (name: string, range: TimeRange) =>
      request(`/nodes/${encodeURIComponent(name)}/metrics${qs({ range })}`),
    listInstances: (f: InstanceFilter = {}) =>
      request(
        `/instances${qs({ type: f.type, node: f.node, status: f.status })}`,
      ),
    getInstance: (type: InstanceType, vmid: number) =>
      request(`/instances/${type}/${vmid}`),
    getInstanceMetrics: (type: InstanceType, vmid: number, range: TimeRange) =>
      request(`/instances/${type}/${vmid}/metrics${qs({ range })}`),
    listStorage: () => request("/storage"),
    listNetworkInterfaces: () => request("/network/interfaces"),
    getNetworkMetrics: (range: TimeRange, iface?: string) =>
      request(`/network/metrics${qs({ range, interface: iface })}`),
    listActivity: (q: ActivityQuery = {}) =>
      request(`/activity${qs({ ...q })}`),
    performPowerAction: (req: PowerActionRequest) =>
      request(`/instances/${req.type}/${req.vmid}/actions`, {
        method: "POST",
        body: JSON.stringify({ action: req.action, node: req.node }),
      }),
    getTask: (id: string) => request(`/tasks/${encodeURIComponent(id)}`),
    getSettings: () => request("/settings"),
    updateSettings: (u: SettingsUpdate) =>
      request("/settings", { method: "PATCH", body: JSON.stringify(u) }),
    testConnection: () =>
      request("/settings/connection/test", { method: "POST" }),
    listUsers: () => request("/users"),
    getMe: () => request("/auth/me"),
    login: (req: LoginRequest) =>
      request("/auth/login", { method: "POST", body: JSON.stringify(req) }),
    logout: () => request("/auth/logout", { method: "POST" }),
  };
}
