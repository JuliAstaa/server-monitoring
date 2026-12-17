<script lang="ts">
	import type { Instance } from "#lib/api/types.js";
	import StatusLabel from "#lib/components/common/StatusLabel.svelte";
	import { instanceStatusSpec } from "#lib/components/common/status.js";
	import { tasks } from "#lib/state/tasks.svelte.js";
	import { inProgressSpec } from "./actions.js";

	/** Instance status, or "Rebooting…" with a spinner while a task for it is in flight. */
	let { instance }: { instance: Pick<Instance, "type" | "vmid" | "status"> } = $props();
	const task = $derived(tasks.activeFor(instance.type, instance.vmid));
</script>

<StatusLabel spec={task ? inProgressSpec(task) : instanceStatusSpec(instance.status)} />
