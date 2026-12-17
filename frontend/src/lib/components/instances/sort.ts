import type { Instance } from "#lib/api/types.js";
import { ratio } from "#lib/format.js";

export type SortKey = "vmid" | "name" | "node" | "status" | "cpu" | "memory" | "disk" | "uptime";
export interface SortState {
	key: SortKey;
	dir: "asc" | "desc";
}

const STATUS_ORDER = { running: 0, paused: 1, stopped: 2, unknown: 3 } as const;

function sortValue(i: Instance, k: SortKey): number | string {
	switch (k) {
		case "cpu":
			return i.cpu.usage;
		case "memory":
			return ratio(i.memory.used, i.memory.total);
		case "disk":
			return ratio(i.disk.used, i.disk.total);
		case "status":
			return STATUS_ORDER[i.status];
		default:
			return i[k];
	}
}

/** Returns a sorted copy. */
export function sortInstances(list: Instance[], sort: SortState): Instance[] {
	return [...list].sort((a, b) => {
		const av = sortValue(a, sort.key);
		const bv = sortValue(b, sort.key);
		const cmp = typeof av === "string" ? av.localeCompare(String(bv)) : av - (bv as number);
		return sort.dir === "asc" ? cmp : -cmp;
	});
}

/** Search across name, ID, OS, IP and tags. */
export function matchesSearch(i: Instance, q: string): boolean {
	if (!q) return true;
	return `${i.vmid} ${i.name} ${i.os} ${i.ip ?? ""} ${i.tags.join(" ")}`.toLowerCase().includes(q);
}
