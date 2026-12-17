<script lang="ts">
	import * as Card from "#lib/components/ui/card/index.js";
	import { Skeleton } from "#lib/components/ui/skeleton/index.js";
	import StatCardSkeleton from "./StatCardSkeleton.svelte";

	/** Loading shape for instance and node detail pages: header, five cards, four charts. */
	let { label = "Loading" }: { label?: string } = $props();
</script>

<div class="flex flex-col gap-6" aria-busy="true" aria-label={label}>
	<div class="flex items-center gap-4">
		<Skeleton class="size-12 rounded-xl" />
		<div class="space-y-2">
			<Skeleton class="h-6 w-48" />
			<Skeleton class="h-3.5 w-72" />
		</div>
	</div>
	<div class="grid grid-cols-2 gap-4 md:grid-cols-3 xl:grid-cols-5">
		{#each { length: 5 }, i (i)}<StatCardSkeleton />{/each}
	</div>
	<div class="grid gap-4 lg:grid-cols-2">
		{#each { length: 4 }, i (i)}
			<Card.Root class="p-5">
				<Skeleton class="mb-4 h-4 w-32" />
				<Skeleton class="h-[200px] w-full" />
			</Card.Root>
		{/each}
	</div>
</div>
