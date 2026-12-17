<script lang="ts">
	import { Play, Power, RotateCcw, Square } from "@lucide/svelte";
	import type { InstanceDetail, PowerAction } from "#lib/api/types.js";
	import { Button, type ButtonVariant } from "#lib/components/ui/button/index.js";
	import * as Tooltip from "#lib/components/ui/tooltip/index.js";
	import InstanceIcon from "#lib/components/common/InstanceIcon.svelte";
	import InstanceTypeBadge from "#lib/components/common/InstanceTypeBadge.svelte";
	import { createConnectionQuery } from "#lib/queries/index.js";
	import { tasks } from "#lib/state/tasks.svelte.js";
	import { actionAvailability } from "../actions.js";
	import InstanceStatus from "../InstanceStatus.svelte";
	import PowerActionDialog from "../PowerActionDialog.svelte";

	let { inst }: { inst: InstanceDetail } = $props();

	const conn = createConnectionQuery();
	let action = $state<PowerAction | null>(null);

	const avail = $derived(actionAvailability(inst, tasks.activeFor(inst.type, inst.vmid), conn.data));

	const BUTTONS: { action: PowerAction; label: string; icon: typeof Play; variant: ButtonVariant }[] = [
		{ action: "start", label: "Start", icon: Play, variant: "default" },
		{ action: "shutdown", label: "Shutdown", icon: Power, variant: "secondary" },
		{ action: "reboot", label: "Reboot", icon: RotateCcw, variant: "secondary" },
		{ action: "stop", label: "Stop", icon: Square, variant: "danger-outline" },
	];
	// Stopped → Start only; running → Shutdown, Reboot, Stop. Unknown shows the running set, all disabled.
	const visible = $derived(
		BUTTONS.filter((b) => (inst.status === "stopped" ? b.action === "start" : b.action !== "start"))
	);
</script>

<div class="flex flex-col gap-4 lg:flex-row lg:items-start lg:justify-between">
	<div class="flex min-w-0 items-start gap-4">
		<InstanceIcon type={inst.type} class="size-12 shrink-0 rounded-xl [&_svg]:size-6" />
		<div class="min-w-0">
			<div class="flex flex-wrap items-center gap-2">
				<h1 class="text-page font-semibold tracking-[-0.01em] break-all">{inst.name}</h1>
				<InstanceTypeBadge type={inst.type} />
				<InstanceStatus instance={inst} />
			</div>
			<div class="mt-1 flex flex-wrap items-center gap-x-3 gap-y-1 text-[13px] text-muted-foreground">
				<span class="tabular">ID {inst.vmid}</span>
				<span aria-hidden="true">·</span>
				<a href={`/nodes/${encodeURIComponent(inst.node)}`} class="hover:text-foreground">{inst.node}</a>
				<span aria-hidden="true">·</span>
				<span>{inst.os}</span>
				{#if inst.ip}
					<span aria-hidden="true">·</span>
					<span class="font-mono text-[12px]">{inst.ip}</span>
				{/if}
			</div>
		</div>
	</div>
	<div class="flex flex-wrap gap-2">
		{#each visible as b (b.action)}
			{@const reason = avail.reason[b.action]}
			{#if reason}
				<!-- aria-disabled instead of disabled: the button stays focusable and hoverable so the reason is reachable. -->
				<Tooltip.Root>
					<Tooltip.Trigger>
						{#snippet child({ props })}
							<Button
								{...props}
								variant={b.variant}
								aria-disabled="true"
								class="cursor-not-allowed opacity-50"
								onclick={(e: MouseEvent) => e.preventDefault()}
							>
								<b.icon aria-hidden="true" />
								{b.label}<span class="sr-only">{`, unavailable: ${reason}`}</span>
							</Button>
						{/snippet}
					</Tooltip.Trigger>
					<Tooltip.Content>{reason}</Tooltip.Content>
				</Tooltip.Root>
			{:else}
				<Button variant={b.variant} onclick={() => (action = b.action)}>
					<b.icon aria-hidden="true" />
					{b.label}
				</Button>
			{/if}
		{/each}
	</div>
</div>

{#if action}
	<PowerActionDialog target={inst} {action} onClose={() => (action = null)} />
{/if}
