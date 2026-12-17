<script lang="ts">
	import { Skeleton } from "#lib/components/ui/skeleton/index.js";
	import { cn } from "#lib/utils.js";

	let { rows = 6, cols = 6 }: { rows?: number; cols?: number } = $props();
</script>

<div class="divide-y divide-border" aria-busy="true" aria-label="Loading">
	<div class="flex gap-6 px-4 py-3">
		{#each { length: cols } as _, i (i)}<Skeleton class="h-3 flex-1" />{/each}
	</div>
	{#each { length: rows } as _, r (r)}
		<div class="flex items-center gap-6 px-4 py-4">
			{#each { length: cols } as _, i (i)}<Skeleton class={cn("h-3.5 flex-1", i === 1 && "flex-[2]")} />{/each}
		</div>
	{/each}
</div>
