import { createQuery, keepPreviousData } from "@tanstack/svelte-query";
import { api, type InstanceFilter } from "#lib/api/client.js";
import type { ActivityQuery, InstanceType, TimeRange } from "#lib/api/types.js";
import { qk } from "./keys.js";

export { qk } from "./keys.js";

/*
 * svelte-query v6 (runes): options are passed as a function so they stay reactive.
 * Arguments are getters, so callers pass `() => range` and the query follows changes.
 * Never destructure the returned object; read `query.data`, `query.isLoading`, etc.
 */

type Get<T> = () => T;

const LIVE = 15_000;
const METRICS = 60_000;
const ACTIVITY = 30_000;

export const createConnectionQuery = () =>
	createQuery(() => ({ queryKey: qk.connection, queryFn: api.getConnection, refetchInterval: LIVE, retry: false }));

export const createSummaryQuery = () =>
	createQuery(() => ({ queryKey: qk.summary, queryFn: api.getSummary, refetchInterval: LIVE }));

export const createClusterMetricsQuery = (range: Get<TimeRange>) =>
	createQuery(() => ({
		queryKey: qk.clusterMetrics(range()),
		queryFn: () => api.getClusterMetrics(range()),
		placeholderData: keepPreviousData,
		refetchInterval: METRICS,
	}));

export const createNodesQuery = () =>
	createQuery(() => ({ queryKey: qk.nodes, queryFn: api.listNodes, refetchInterval: LIVE }));

export const createNodeQuery = (name: Get<string>) =>
	createQuery(() => ({ queryKey: qk.node(name()), queryFn: () => api.getNode(name()), refetchInterval: LIVE }));

export const createNodeMetricsQuery = (name: Get<string>, range: Get<TimeRange>) =>
	createQuery(() => ({
		queryKey: qk.nodeMetrics(name(), range()),
		queryFn: () => api.getNodeMetrics(name(), range()),
		placeholderData: keepPreviousData,
		refetchInterval: METRICS,
	}));

export const createInstancesQuery = (filter: Get<InstanceFilter> = () => ({})) =>
	createQuery(() => ({
		queryKey: qk.instances(filter()),
		queryFn: () => api.listInstances(filter()),
		refetchInterval: LIVE,
	}));

export const createInstanceQuery = (type: Get<InstanceType>, vmid: Get<number>) =>
	createQuery(() => ({
		queryKey: qk.instance(type(), vmid()),
		queryFn: () => api.getInstance(type(), vmid()),
		refetchInterval: LIVE,
	}));

export const createInstanceMetricsQuery = (type: Get<InstanceType>, vmid: Get<number>, range: Get<TimeRange>) =>
	createQuery(() => ({
		queryKey: qk.instanceMetrics(type(), vmid(), range()),
		queryFn: () => api.getInstanceMetrics(type(), vmid(), range()),
		placeholderData: keepPreviousData,
		refetchInterval: METRICS,
	}));

export const createStorageQuery = () =>
	createQuery(() => ({ queryKey: qk.storage, queryFn: api.listStorage, refetchInterval: METRICS }));

export const createInterfacesQuery = () =>
	createQuery(() => ({ queryKey: qk.interfaces, queryFn: api.listNetworkInterfaces, refetchInterval: LIVE }));

export const createNetworkMetricsQuery = (range: Get<TimeRange>, iface: Get<string | undefined> = () => undefined) =>
	createQuery(() => ({
		queryKey: qk.networkMetrics(range(), iface()),
		queryFn: () => api.getNetworkMetrics(range(), iface()),
		placeholderData: keepPreviousData,
		refetchInterval: METRICS,
	}));

export const createActivityQuery = (query: Get<ActivityQuery> = () => ({})) =>
	createQuery(() => ({
		queryKey: qk.activity(query()),
		queryFn: () => api.listActivity(query()),
		placeholderData: keepPreviousData,
		refetchInterval: ACTIVITY,
	}));

export const createSettingsQuery = () => createQuery(() => ({ queryKey: qk.settings, queryFn: api.getSettings }));

export const createUsersQuery = () => createQuery(() => ({ queryKey: qk.users, queryFn: api.listUsers }));

/** The signed-in user (account menu, role-aware UI). */
export const createMeQuery = () =>
	createQuery(() => ({ queryKey: qk.me, queryFn: api.getMe, staleTime: 60_000, retry: false }));
