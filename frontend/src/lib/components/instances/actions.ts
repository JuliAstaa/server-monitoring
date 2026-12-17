import type { ConnectionState, Instance, PowerAction } from "#lib/api/types.js";
import type { Task } from "#lib/api/types.js";
import { ACTION_ING } from "#lib/state/tasks.svelte.js";
import type { StatusSpec } from "#lib/components/common/status.js";

export const POWER_ACTIONS: PowerAction[] = ["start", "shutdown", "reboot", "stop"];

export interface ActionAvailability {
	busy: boolean;
	offline: boolean;
	can: Record<PowerAction, boolean>;
	/** Why an action is unavailable, for tooltips. Undefined when it is allowed. */
	reason: Record<PowerAction, string | undefined>;
}

/** Which power actions are allowed right now, and why not when they aren't. */
export function actionAvailability(
	inst: Pick<Instance, "status" | "node">,
	task: Task | undefined,
	conn: ConnectionState | undefined
): ActionAvailability {
	const busy = !!task;
	const apiDown = conn?.status === "disconnected";
	const nodeDown = inst.status === "unknown";
	const running = inst.status === "running";

	const blocker = busy
		? `${ACTION_ING[task!.action]} is in progress.`
		: apiDown
			? "Proxmox is unreachable."
			: nodeDown
				? `Node ${inst.node} is offline.`
				: undefined;

	const reason = {} as Record<PowerAction, string | undefined>;
	for (const a of POWER_ACTIONS) {
		const stateOk = a === "start" ? inst.status === "stopped" : running;
		reason[a] = blocker ?? (stateOk ? undefined : a === "start" ? "Already running." : "Not running.");
	}
	const can = Object.fromEntries(POWER_ACTIONS.map((a) => [a, !reason[a]])) as Record<PowerAction, boolean>;
	return { busy, offline: apiDown || nodeDown, can, reason };
}

/** Status label shown instead of the instance status while a task runs ("Rebooting…"). */
export const inProgressSpec = (task: Task): StatusSpec => ({
	tone: "info",
	label: `${ACTION_ING[task.action]}…`,
	marker: "spin",
});
