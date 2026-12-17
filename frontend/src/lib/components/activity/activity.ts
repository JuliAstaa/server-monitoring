import { Box, Database, Monitor, PlugZap, Server, Settings2 } from "@lucide/svelte";
import type { ResourceType } from "#lib/api/types.js";

export const ACTION_LABELS: Record<string, string> = {
	start: "Start",
	shutdown: "Shutdown",
	reboot: "Reboot",
	stop: "Stop",
	backup: "Backup",
	storage_warning: "Storage warning",
	node_offline: "Node offline",
	connection_lost: "Connection lost",
	config_update: "Config update",
};

export const RESOURCE_ICON = { vm: Monitor, lxc: Box, node: Server, storage: Database, connection: PlugZap, system: Settings2 };

export const RESOURCE_LABEL: Record<ResourceType, string> = {
	vm: "VM",
	lxc: "Container",
	node: "Node",
	storage: "Storage",
	connection: "Connection",
	system: "System",
};

/** Date-range filter: days back, 0 = all time. */
export const DATE_RANGES = [
	{ value: "24h", label: "Last 24 hours", days: 1 },
	{ value: "7d", label: "Last 7 days", days: 7 },
	{ value: "30d", label: "Last 30 days", days: 30 },
	{ value: "all", label: "All time", days: 0 },
] as const;
export type DateRange = (typeof DATE_RANGES)[number]["value"];
