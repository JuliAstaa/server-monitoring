<script lang="ts">
	import type { Snippet } from "svelte";

	interface Props {
		title: string;
		description?: string;
		actions?: Snippet;
		meta?: Snippet;
	}
	let { title, description, actions, meta }: Props = $props();
</script>

<div class="flex flex-col gap-4 sm:flex-row sm:items-end sm:justify-between">
	<div class="min-w-0">
		<h1 class="text-page font-semibold tracking-[-0.01em] text-foreground">{title}</h1>
		{#if description}<p class="mt-1 text-[13px] text-muted-foreground">{description}</p>{/if}
		{@render meta?.()}
	</div>
	{#if actions}<div class="flex flex-wrap items-center gap-2">{@render actions()}</div>{/if}
</div>
