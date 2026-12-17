<script lang="ts">
	import { goto } from "$app/navigation";
	import { Ellipsis, Eye, Play, Power, RotateCcw, Square } from "@lucide/svelte";
	import type { Instance, PowerAction } from "#lib/api/types.js";
	import { buttonVariants } from "#lib/components/ui/button/index.js";
	import * as DropdownMenu from "#lib/components/ui/dropdown-menu/index.js";
	import { instanceHref } from "#lib/instances.js";
	import { createConnectionQuery } from "#lib/queries/index.js";
	import { tasks } from "#lib/state/tasks.svelte.js";
	import { cn } from "#lib/utils.js";
	import { actionAvailability } from "./actions.js";
	import PowerActionDialog from "./PowerActionDialog.svelte";

	/** Row/card "⋯" menu. Clicks never reach the row, so opening the menu doesn't navigate. */
	let { instance }: { instance: Instance } = $props();

	const conn = createConnectionQuery();
	let action = $state<PowerAction | null>(null);

	const avail = $derived(
		actionAvailability(instance, tasks.activeFor(instance.type, instance.vmid), conn.data)
	);

	const ITEMS: { action: PowerAction; label: string; icon: typeof Play }[] = [
		{ action: "start", label: "Start", icon: Play },
		{ action: "shutdown", label: "Shut down", icon: Power },
		{ action: "reboot", label: "Reboot", icon: RotateCcw },
		{ action: "stop", label: "Force stop", icon: Square },
	];
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="inline-flex" onclick={(e) => e.stopPropagation()} onkeydown={(e) => e.stopPropagation()}>
	<DropdownMenu.Root>
		<DropdownMenu.Trigger
			class={cn(buttonVariants({ variant: "ghost", size: "icon-sm" }), "text-muted-foreground")}
			aria-label={`Actions for ${instance.name}`}
		>
			<Ellipsis aria-hidden="true" />
		</DropdownMenu.Trigger>
		<DropdownMenu.Content align="end" class="w-44">
			{#each ITEMS as item, idx (item.action)}
				{#if idx === 3}<DropdownMenu.Separator />{/if}
				<DropdownMenu.Item
					disabled={!avail.can[item.action]}
					variant={item.action === "stop" ? "destructive" : "default"}
					title={avail.reason[item.action]}
					onSelect={() => (action = item.action)}
				>
					<item.icon aria-hidden="true" />
					{item.label}
				</DropdownMenu.Item>
			{/each}
			<DropdownMenu.Separator />
			<DropdownMenu.Item onSelect={() => goto(instanceHref(instance))}>
				<Eye aria-hidden="true" /> View details
			</DropdownMenu.Item>
		</DropdownMenu.Content>
	</DropdownMenu.Root>
</div>

{#if action}
	<PowerActionDialog target={instance} {action} onClose={() => (action = null)} />
{/if}
