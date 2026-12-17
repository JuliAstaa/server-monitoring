import { Box, Database, Gauge, LayoutDashboard, Monitor, Network, ScrollText, Server, Settings } from "@lucide/svelte";
import type { LucideIcon } from "@lucide/svelte";

export interface NavItem {
	to: string;
	label: string;
	icon: LucideIcon;
	countKey?: "vms" | "lxc" | "nodes";
}

export const NAV: Array<{ group: string; items: NavItem[] }> = [
	{
		group: "General",
		items: [
			{ to: "/", label: "Overview", icon: LayoutDashboard },
			{ to: "/monitoring", label: "Monitoring", icon: Gauge },
		],
	},
	{
		group: "Infrastructure",
		items: [
			{ to: "/vms", label: "Virtual Machines", icon: Monitor, countKey: "vms" },
			{ to: "/containers", label: "LXC Containers", icon: Box, countKey: "lxc" },
			{ to: "/nodes", label: "Nodes", icon: Server, countKey: "nodes" },
			{ to: "/storage", label: "Storage", icon: Database },
			{ to: "/network", label: "Network", icon: Network },
		],
	},
	{
		group: "System",
		items: [
			{ to: "/activity", label: "Activity Logs", icon: ScrollText },
			{ to: "/settings", label: "Settings", icon: Settings },
		],
	},
];

export const PAGE_TITLES: Record<string, { label: string; group: string }> = {
	"": { label: "Overview", group: "General" },
	monitoring: { label: "Monitoring", group: "General" },
	vms: { label: "Virtual Machines", group: "Infrastructure" },
	containers: { label: "LXC Containers", group: "Infrastructure" },
	nodes: { label: "Nodes", group: "Infrastructure" },
	storage: { label: "Storage", group: "Infrastructure" },
	network: { label: "Network", group: "Infrastructure" },
	activity: { label: "Activity Logs", group: "System" },
	settings: { label: "Settings", group: "System" },
};

/** Active-state rule for sidebar links: "/" matches only itself, others match their subtree. */
export function isActivePath(pathname: string, to: string): boolean {
	if (to === "/") return pathname === "/";
	return pathname === to || pathname.startsWith(`${to}/`);
}
