<script lang="ts">
	import PageTitle from "#lib/components/common/PageTitle.svelte";
	import { Database, HardDrive, RefreshCw, ShieldAlert, X } from "@lucide/svelte";
	import type { StorageType } from "#lib/api/types.js";
	import { Button } from "#lib/components/ui/button/index.js";
	import * as Card from "#lib/components/ui/card/index.js";
	import EmptyState from "#lib/components/common/EmptyState.svelte";
	import ErrorState from "#lib/components/common/ErrorState.svelte";
	import FilterSelect from "#lib/components/common/FilterSelect.svelte";
	import PageHeader from "#lib/components/common/PageHeader.svelte";
	import SearchInput from "#lib/components/common/SearchInput.svelte";
	import StatCard from "#lib/components/common/StatCard.svelte";
	import StatCardSkeleton from "#lib/components/common/StatCardSkeleton.svelte";
	import TableSkeleton from "#lib/components/common/TableSkeleton.svelte";
	import { storageThresholds } from "#lib/components/common/usage.js";
	import { formatBytes, formatPct } from "#lib/format.js";
	import { createNodesQuery, createSettingsQuery, createStorageQuery } from "#lib/queries/index.js";
	import { STORAGE_TYPE_LABEL } from "./storage.js";
	import StorageTable from "./StorageTable.svelte";

	const q = createStorageQuery();
	const nodes = createNodesQuery();
	const settings = createSettingsQuery();

	let search = $state("");
	let node = $state("all");
	let type = $state("all");

	const { warn, crit } = $derived(storageThresholds(settings.data?.monitoring));
	const pools = $derived(q.data ?? []);
	const ratioOf = (p: { used: number; total: number }) => (p.total > 0 ? p.used / p.total : 0);

	/** Sorted by usage, fullest first, so pools needing attention lead. */
	const rows = $derived.by(() => {
		const s = search.trim().toLowerCase();
		return pools
			.filter(
				(p) =>
					(node === "all" || (node === "shared" ? p.shared : p.node === node)) &&
					(type === "all" || p.type === type) &&
					(!s || `${p.id} ${p.content.join(" ")}`.toLowerCase().includes(s))
			)
			.sort((a, b) => ratioOf(b) - ratioOf(a));
	});

	const stats = $derived.by(() => {
		const available = pools.filter((p) => p.status === "available");
		const total = available.reduce((a, p) => a + p.total, 0);
		const used = available.reduce((a, p) => a + p.used, 0);
		const attention =
			available.filter((p) => ratioOf(p) >= warn).length + pools.filter((p) => p.status !== "available").length;
		return { available: available.length, total, used, attention };
	});

	const nodeOptions = $derived([
		{ value: "all", label: "All nodes" },
		{ value: "shared", label: "Shared only" },
		...(nodes.data ?? []).map((n) => ({ value: n.name, label: n.name })),
	]);
	const typeOptions = $derived([
		{ value: "all", label: "All types" },
		...[...new Set(pools.map((p) => p.type))].map((t: StorageType) => ({ value: t, label: STORAGE_TYPE_LABEL[t] ?? t })),
	]);
	const filtersActive = $derived(search !== "" || node !== "all" || type !== "all");
	const clear = () => {
		search = "";
		node = "all";
		type = "all";
	};
</script>

<PageTitle title="Storage" />

<div class="flex flex-col gap-6">
	<PageHeader title="Storage" description="Capacity and health of every storage pool, local and shared.">
		{#snippet actions()}
			<Button onclick={() => q.refetch()} disabled={q.isFetching}>
				<RefreshCw class={q.isFetching ? "animate-spin" : ""} aria-hidden="true" /> Refresh
			</Button>
		{/snippet}
	</PageHeader>

	<section aria-label="Summary" class="grid grid-cols-2 gap-4 xl:grid-cols-4">
		{#if !q.data}
			{#each { length: 4 }, i (i)}<StatCardSkeleton />{/each}
		{:else}
			<StatCard icon={Database} label="Total capacity" value={formatBytes(stats.total)} sub={`${stats.available} available pools`} />
			<StatCard
				icon={HardDrive}
				label="Used"
				value={formatBytes(stats.used)}
				sub={stats.total ? `${formatPct(stats.used / stats.total)} of capacity` : "–"}
			/>
			<StatCard
				icon={HardDrive}
				label="Available"
				value={formatBytes(stats.total - stats.used)}
				accent="success"
				sub="Free across all pools"
			/>
			<StatCard
				icon={ShieldAlert}
				label="Needs attention"
				value={stats.attention}
				accent={stats.attention ? "warning" : "success"}
				sub={`Above ${Math.round(warn * 100)}% or unavailable`}
			/>
		{/if}
	</section>

	<Card.Root class="overflow-hidden">
		<div class="flex flex-wrap items-center gap-2 border-b border-border p-3">
			<SearchInput bind:value={search} placeholder="Search storage or content" label="Search storage" />
			<FilterSelect value={node} label="Filter by node" options={nodeOptions} onChange={(v) => (node = v)} />
			<FilterSelect value={type} label="Filter by type" options={typeOptions} onChange={(v) => (type = v)} class="w-[160px]" />
			{#if filtersActive}
				<Button variant="ghost" size="sm" onclick={clear}><X aria-hidden="true" /> Clear</Button>
			{/if}
			{#if q.data}
				<span class="ml-auto hidden text-[12px] text-muted-foreground sm:inline">{rows.length} of {pools.length}</span>
			{/if}
		</div>
		{#if q.isLoading}
			<TableSkeleton rows={8} cols={7} />
		{:else if q.error && !q.data}
			<ErrorState error={q.error} onRetry={() => q.refetch()} />
		{:else if pools.length === 0}
			<EmptyState
				icon={Database}
				title="No available storage"
				description="No storage pools are configured or reachable. Add storage in Proxmox under Datacenter › Storage."
			/>
		{:else if rows.length === 0}
			<EmptyState title="No storage matches these filters" description="Try a different search term or clear the filters.">
				{#snippet action()}<Button size="sm" onclick={clear}>Clear filters</Button>{/snippet}
			</EmptyState>
		{:else}
			<StorageTable {rows} {warn} {crit} />
		{/if}
	</Card.Root>
</div>
