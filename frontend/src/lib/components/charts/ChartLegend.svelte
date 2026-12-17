<script lang="ts">
	import { cn } from "#lib/utils.js";
	import type { SeriesDef } from "./series.js";

	/** Legend for 2+ series. Text uses text tokens; only the short line key carries the series color. */
	let { series, class: className }: { series: SeriesDef[]; class?: string } = $props();
</script>

<div class={cn("flex flex-wrap items-center gap-4 text-[12px] text-foreground/80", className)}>
	{#each series as s (s.key)}
		<span class="inline-flex items-center gap-1.5">
			<span class="block h-0.5 w-3.5 rounded-full" style:background={s.color}></span>
			{s.label}
		</span>
	{/each}
</div>
