<script lang="ts">
	import { Box, Monitor } from "@lucide/svelte";
	import type { InstanceType } from "#lib/api/types.js";
	import { cn } from "#lib/utils.js";

	/** VM vs LXC: same language, distinguished by icon, label and a subtle tint. */
	let { type, class: className }: { type: InstanceType; class?: string } = $props();
	const vm = $derived(type === "qemu");
</script>

<span
	class={cn(
		"inline-flex items-center gap-1 rounded-md px-1.5 py-0.5 text-[11px] font-semibold tracking-wide uppercase",
		vm ? "bg-primary/10 text-primary" : "bg-chart-2/10 text-chart-2",
		className
	)}
>
	{#if vm}<Monitor class="size-3" aria-hidden="true" />{:else}<Box class="size-3" aria-hidden="true" />{/if}
	{vm ? "VM" : "LXC"}
</span>
