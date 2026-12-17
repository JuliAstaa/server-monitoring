import type { InstanceFilter } from "#lib/api/client.js";
import type { ActivityQuery, InstanceType, TimeRange } from "#lib/api/types.js";

/** Query keys in one place so mutations and task completion can invalidate precisely (mirrors the React `qk`). */
export const qk = {
	connection: ["connection"] as const,
	summary: ["summary"] as const,
	clusterMetrics: (r: TimeRange) => ["metrics", "cluster", r] as const,
	nodes: ["nodes"] as const,
	node: (n: string) => ["nodes", n] as const,
	nodeMetrics: (n: string, r: TimeRange) => ["metrics", "node", n, r] as const,
	instances: (f: InstanceFilter = {}) => ["instances", f] as const,
	instance: (t: InstanceType, id: number) => ["instance", t, id] as const,
	instanceMetrics: (t: InstanceType, id: number, r: TimeRange) => ["metrics", "instance", t, id, r] as const,
	storage: ["storage"] as const,
	interfaces: ["network", "interfaces"] as const,
	networkMetrics: (r: TimeRange, i?: string) => ["metrics", "network", r, i ?? "all"] as const,
	activity: (q: ActivityQuery = {}) => ["activity", q] as const,
	settings: ["settings"] as const,
	users: ["users"] as const,
	me: ["auth", "me"] as const,
};
