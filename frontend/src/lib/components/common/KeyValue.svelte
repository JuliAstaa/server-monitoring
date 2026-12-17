<script lang="ts">
	import type { Snippet } from "svelte";
	import { cn } from "#lib/utils.js";

	/** Definition list for detail pages. A value may be text or a snippet; empty values show a dash. */
	type Value = string | number | null | undefined | Snippet;
	let { items, class: className }: { items: Array<[string, Value]>; class?: string } = $props();
</script>

<dl class={cn("divide-y divide-border", className)}>
	{#each items as [k, v] (k)}
		<div class="flex items-start justify-between gap-4 py-2.5 text-[13px]">
			<dt class="text-muted-foreground">{k}</dt>
			<dd class="min-w-0 text-right font-medium break-words text-foreground">
				{#if typeof v === "function"}{@render v()}{:else}{v ?? "–"}{/if}
			</dd>
		</div>
	{/each}
</dl>
