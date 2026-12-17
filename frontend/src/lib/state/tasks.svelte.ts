import type { QueryClient } from "@tanstack/svelte-query";
import { SvelteSet } from "svelte/reactivity";
import { api } from "#lib/api/client.js";
import type { InstanceType, PowerAction, Task } from "#lib/api/types.js";

export const ACTION_LABEL: Record<PowerAction, string> = {
	start: "Start",
	shutdown: "Shut down",
	reboot: "Reboot",
	stop: "Stop",
};

export const ACTION_ING: Record<PowerAction, string> = {
	start: "Starting",
	shutdown: "Shutting down",
	reboot: "Rebooting",
	stop: "Stopping",
};

const POLL_MS = 700;
const SUCCESS_DISMISS_MS = 6_000;
const MAX_TRACKED = 12;
const MAX_VISIBLE = 4;

export const isTerminal = (t: Task) => t.status === "success" || t.status === "failed";

/**
 * Tracks asynchronous Proxmox tasks (module singleton).
 *
 * A task only reads "completed" once the backend reports `status: "success"`.
 * Until then it is Pending or Running; nothing is changed optimistically.
 */
class TaskTracker {
	tasks = $state<Task[]>([]);
	#dismissed = new SvelteSet<string>();

	readonly visible = $derived(this.tasks.filter((t) => !this.#dismissed.has(t.id)).slice(0, MAX_VISIBLE));
	readonly hasOpen = $derived(this.tasks.some((t) => !isTerminal(t)));

	track(task: Task) {
		this.tasks = [task, ...this.tasks.filter((t) => t.id !== task.id)].slice(0, MAX_TRACKED);
	}

	dismiss(id: string) {
		this.#dismissed.add(id);
	}

	/** The in-flight task for an instance, if any. Power actions are blocked while one exists. */
	activeFor(type: InstanceType, vmid: number): Task | undefined {
		return this.tasks.find((t) => t.target.type === type && t.target.vmid === vmid && !isTerminal(t));
	}

	/**
	 * Polls open tasks until they finish, then refreshes the affected queries.
	 * Call from a component `$effect`; returns the cleanup.
	 */
	startPolling(qc: QueryClient): () => void {
		let busy = false;

		const tick = async () => {
			const open = this.tasks.filter((t) => !isTerminal(t));
			if (busy || open.length === 0) return;
			busy = true;
			try {
				// A failed poll keeps the previous state; the next tick retries.
				const updates = await Promise.all(open.map((t) => api.getTask(t.id).catch(() => t)));
				const byId = new Map(updates.map((u) => [u.id, u]));
				this.tasks = this.tasks.map((t) => byId.get(t.id) ?? t);
				for (const u of updates) {
					if (!isTerminal(u)) continue;
					this.#invalidate(qc, u);
					// Not tied to the polling lifecycle: polling stops as soon as nothing is open.
					if (u.status === "success") setTimeout(() => this.dismiss(u.id), SUCCESS_DISMISS_MS);
				}
			} finally {
				busy = false;
			}
		};

		const interval = setInterval(tick, POLL_MS);
		return () => clearInterval(interval);
	}

	#invalidate(qc: QueryClient, t: Task) {
		qc.invalidateQueries({ queryKey: ["instances"] });
		qc.invalidateQueries({ queryKey: ["instance", t.target.type, t.target.vmid] });
		qc.invalidateQueries({ queryKey: ["summary"] });
		qc.invalidateQueries({ queryKey: ["nodes"] });
		qc.invalidateQueries({ queryKey: ["activity"] });
	}
}

export const tasks = new TaskTracker();
