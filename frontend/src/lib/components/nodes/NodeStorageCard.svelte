<script lang="ts">
	import * as Card from "#lib/components/ui/card/index.js";
	import { Skeleton } from "#lib/components/ui/skeleton/index.js";
	import UsageBar from "#lib/components/common/UsageBar.svelte";
	import { storageThresholds } from "#lib/components/common/usage.js";
	import { formatPct } from "#lib/format.js";
	import { createSettingsQuery, createStorageQuery } from "#lib/queries/index.js";

	/** Pools local to this node plus shared pools. */
	let { node }: { node: string } = $props();

	const storage = createStorageQuery();
	const settings = createSettingsQuery();
	const { warn, crit } = $derived(storageThresholds(settings.data?.monitoring));
	const pools = $derived((storage.data ?? []).filter((s) => s.node === node || s.shared));
</script>

<Card.Root>
	<Card.Header>
		<Card.Title>Storage</Card.Title>
		<a href="/storage" class="text-[12px] font-medium text-primary hover:underline">View all</a>
	</Card.Header>
	<Card.Content class="space-y-3.5">
		{#if storage.isLoading}
			{#each { length: 3 }, i (i)}<Skeleton class="h-8 w-full" />{/each}
		{:else if storage.error && !storage.data}
			<p class="text-[13px] text-muted-foreground">Storage unavailable.</p>
		{:else if pools.length === 0}
			<p class="text-[13px] text-muted-foreground">No storage attached.</p>
		{:else}
			{#each pools as p (`${p.node}-${p.id}`)}
				{@const ok = p.status === "available" && p.total > 0}
				<div>
					<div class="mb-1.5 flex items-baseline justify-between gap-2 text-[12px]">
						<span class="truncate text-[13px] font-medium">
							{p.id} <span class="font-normal text-muted-foreground">{p.shared ? "shared" : p.type}</span>
						</span>
						<span class="tabular text-muted-foreground">{ok ? formatPct(p.used / p.total) : "Unavailable"}</span>
					</div>
					<UsageBar value={ok ? p.used / p.total : 0} {warn} {crit} label={`${p.id} usage`} />
				</div>
			{/each}
		{/if}
	</Card.Content>
</Card.Root>
