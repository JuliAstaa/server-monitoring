import type { Instance } from "#lib/api/types.js";

/** Detail route for a VM or container. */
export function instanceHref(i: Pick<Instance, "type" | "vmid">): string {
	return `/${i.type === "qemu" ? "vms" : "containers"}/${i.vmid}`;
}
