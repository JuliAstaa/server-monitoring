<script lang="ts">
	import { Box, Monitor } from "@lucide/svelte";
	import type { InstanceType } from "#lib/api/types.js";
	import { cn } from "#lib/utils.js";

	/** VM vs LXC: same language, distinguished by icon and a subtle tint (primary vs teal). */
	let { type, class: className }: { type: InstanceType; class?: string } = $props();
	const vm = $derived(type === "qemu");
</script>

<span
	class={cn(
		"flex size-8 shrink-0 items-center justify-center rounded-lg",
		vm ? "bg-primary/10 text-primary" : "bg-chart-2/10 text-chart-2",
		className
	)}
>
	{#if vm}<Monitor class="size-4" aria-hidden="true" />{:else}<Box class="size-4" aria-hidden="true" />{/if}
</span>
