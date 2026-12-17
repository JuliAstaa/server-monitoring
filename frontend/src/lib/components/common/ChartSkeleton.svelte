<script lang="ts">
	import { Skeleton } from "#lib/components/ui/skeleton/index.js";

	/** Chart-shaped placeholder: faint grid plus a soft area silhouette. */
	let { height = 220 }: { height?: number } = $props();
</script>

<div class="flex flex-col justify-end gap-2" style:height={`${height}px`} aria-busy="true" aria-label="Loading chart">
	<div class="relative flex-1 overflow-hidden rounded-lg">
		<div class="absolute inset-0 flex flex-col justify-between py-2">
			{#each [0, 1, 2, 3] as i (i)}<div class="h-px bg-foreground/[0.05]"></div>{/each}
		</div>
		<Skeleton
			class="absolute inset-x-0 bottom-0 h-1/2 rounded-none opacity-60 [clip-path:polygon(0_60%,12%_40%,25%_55%,38%_30%,52%_45%,65%_20%,78%_38%,90%_25%,100%_35%,100%_100%,0_100%)]"
		/>
	</div>
	<div class="flex justify-between">
		{#each [0, 1, 2, 3, 4] as i (i)}<Skeleton class="h-2.5 w-8" />{/each}
	</div>
</div>
