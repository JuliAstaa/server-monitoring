<script lang="ts">
	import type { ClusterSummary } from "#lib/api/types.js";
	import * as Card from "#lib/components/ui/card/index.js";
	import { Skeleton } from "#lib/components/ui/skeleton/index.js";
	import UsageBar from "#lib/components/common/UsageBar.svelte";
	import { storageThresholds } from "#lib/components/common/usage.js";
	import { formatBytes, formatPct, ratio } from "#lib/format.js";
	import { createSettingsQuery, createStorageQuery } from "#lib/queries/index.js";

	/** Storage is shown as the three fullest pools with meters, not as a chart. */
	let { summary, loading }: { summary?: ClusterSummary; loading: boolean } = $props();

	const storage = createStorageQuery();
	const settings = createSettingsQuery();

	const { warn, crit } = $derived(storageThresholds(settings.data?.monitoring));
	const top = $derived(
		(storage.data ?? [])
			.filter((p) => p.status === "available" && p.total > 0)
			.sort((a, b) => b.used / b.total - a.used / a.total)
			.slice(0, 3)
	);
</script>

<Card.Root class="min-w-0">
	<Card.Header class="pb-1">
		<div class="min-w-0">
			<Card.Title class="text-[13px] font-normal text-muted-foreground">Storage</Card.Title>
			{#if loading}
				<Skeleton class="mt-2 h-7 w-20" />
				<Skeleton class="mt-2 h-3 w-32" />
			{:else}
				<div class="tabular mt-1 text-metric font-semibold tracking-[-0.01em]">
					{summary ? formatPct(ratio(summary.storage.used, summary.storage.total)) : "–"}
				</div>
				<div class="truncate text-[12px] text-muted-foreground">
					{summary
						? `${formatBytes(summary.storage.used)} of ${formatBytes(summary.storage.total)}`
						: "Unavailable"}
				</div>
			{/if}
		</div>
		<a href="/storage" class="text-[12px] font-medium text-primary hover:underline">Details</a>
	</Card.Header>
	<Card.Content class="pb-4">
		{#if storage.isLoading}
			<Skeleton class="h-16 w-full" />
		{:else if storage.error}
			<div
				class="flex h-16 items-center justify-center rounded-lg bg-surface-muted text-[12px] text-muted-foreground"
			>
				Storage unavailable
			</div>
		{:else if !top.length}
			<div
				class="flex h-16 items-center justify-center rounded-lg bg-surface-muted text-[12px] text-muted-foreground"
			>
				No available storage
			</div>
		{:else}
			<ul class="flex flex-col gap-2.5 pt-1">
				<li class="text-[11px] text-muted-foreground">Fullest pools</li>
				{#each top as p (`${p.node}-${p.id}`)}
					{@const r = p.used / p.total}
					<li class="grid grid-cols-[minmax(0,1fr)_auto] items-center gap-x-3 gap-y-1">
						<span class="truncate text-[12px]">
							{p.id} <span class="text-muted-foreground">{p.shared ? "shared" : p.node}</span>
						</span>
						<span class="tabular text-[12px] font-medium">{formatPct(r)}</span>
						<UsageBar value={r} {warn} {crit} label={`${p.id} usage`} class="col-span-2" />
					</li>
				{/each}
			</ul>
		{/if}
	</Card.Content>
</Card.Root>
