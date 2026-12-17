<script lang="ts">
	import PageTitle from "#lib/components/common/PageTitle.svelte";
	import { ArrowDownToLine, ArrowUpFromLine, Cable, Network, RefreshCw, Waypoints } from "@lucide/svelte";
	import type { TimeRange } from "#lib/api/types.js";
	import { Button } from "#lib/components/ui/button/index.js";
	import * as Card from "#lib/components/ui/card/index.js";
	import ChartCard from "#lib/components/charts/ChartCard.svelte";
	import MetricChart from "#lib/components/charts/MetricChart.svelte";
	import type { SeriesDef } from "#lib/components/charts/series.js";
	import EmptyState from "#lib/components/common/EmptyState.svelte";
	import ErrorState from "#lib/components/common/ErrorState.svelte";
	import FilterSelect from "#lib/components/common/FilterSelect.svelte";
	import PageHeader from "#lib/components/common/PageHeader.svelte";
	import StatCard from "#lib/components/common/StatCard.svelte";
	import StatCardSkeleton from "#lib/components/common/StatCardSkeleton.svelte";
	import TableSkeleton from "#lib/components/common/TableSkeleton.svelte";
	import TimeRangeTabs from "#lib/components/common/TimeRangeTabs.svelte";
	import { formatRate } from "#lib/format.js";
	import { createInterfacesQuery, createNetworkMetricsQuery } from "#lib/queries/index.js";
	import BridgesCard from "./BridgesCard.svelte";
	import InterfacesTable from "./InterfacesTable.svelte";

	const q = createInterfacesQuery();
	let range = $state<TimeRange>("6h");
	let iface = $state("all");
	let node = $state("all");
	const metrics = createNetworkMetricsQuery(
		() => range,
		() => (iface === "all" ? undefined : iface)
	);

	const list = $derived(q.data ?? []);
	const bridges = $derived(list.filter((i) => i.type === "bridge"));
	const stats = $derived.by(() => {
		// Bandwidth from physical NICs only; bridges carry the same bytes again.
		const physical = list.filter((i) => i.type === "eth" && i.status === "up");
		return {
			rx: physical.reduce((a, i) => a + i.rxRate, 0),
			tx: physical.reduce((a, i) => a + i.txRate, 0),
			up: list.filter((i) => i.status === "up").length,
			bridgeNames: new Set(bridges.map((b) => b.name)).size,
			bridgeNodes: new Set(bridges.map((b) => b.node)).size,
		};
	});
	const rows = $derived(list.filter((i) => node === "all" || i.node === node));
	const ifaceOptions = $derived([
		{ value: "all", label: "All interfaces" },
		...list.map((i) => ({ value: i.id, label: `${i.node} · ${i.name}` })),
	]);
	const nodeOptions = $derived([
		{ value: "all", label: "All nodes" },
		...[...new Set(list.map((i) => i.node))].map((n) => ({ value: n, label: n })),
	]);
	const NET: SeriesDef[] = [
		{ key: "netIn", label: "Incoming", color: "var(--chart-1)" },
		{ key: "netOut", label: "Outgoing", color: "var(--chart-2)" },
	];
</script>

<PageTitle title="Network" />

<div class="flex flex-col gap-6">
	<PageHeader title="Network" description="Interfaces, bridges and traffic across all nodes.">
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
			<StatCard icon={ArrowDownToLine} label="Incoming bandwidth" value={formatRate(stats.rx)} sub="Physical interfaces, now" />
			<StatCard icon={ArrowUpFromLine} label="Outgoing bandwidth" value={formatRate(stats.tx)} sub="Physical interfaces, now" />
			<StatCard
				icon={Cable}
				label="Interfaces up"
				accent={stats.up < list.length ? "warning" : "success"}
				sub={`${list.length - stats.up} down`}
			>
				{#snippet value()}
					{stats.up}<span class="text-[15px] font-normal text-muted-foreground">{` / ${list.length}`}</span>
				{/snippet}
			</StatCard>
			<StatCard
				icon={Waypoints}
				label="Bridges"
				value={bridges.length}
				sub={`${stats.bridgeNames} networks on ${stats.bridgeNodes} nodes`}
			/>
		{/if}
	</section>

	<div class="grid gap-4 xl:grid-cols-3">
		<ChartCard
			class="xl:col-span-2"
			title="Network traffic"
			caption={iface === "all" ? "All nodes, all interfaces" : iface.replace(":", " · ")}
			query={metrics}
			height={260}
			emptyDescription="This interface is down or has no traffic history for the selected range."
		>
			{#snippet action()}
				<div class="flex flex-wrap items-center justify-end gap-2">
					<FilterSelect
						value={iface}
						label="Interface"
						options={ifaceOptions}
						onChange={(v) => (iface = v)}
						size="sm"
						class="w-[170px]"
					/>
					<TimeRangeTabs bind:value={range} />
				</div>
			{/snippet}
			{#snippet chart(d)}<MetricChart data={d} {range} height={260} series={NET} format={formatRate} />{/snippet}
		</ChartCard>
		<BridgesCard {bridges} loading={q.isLoading} />
	</div>

	<Card.Root class="overflow-hidden">
		<Card.Header class="items-center">
			<Card.Title>Interfaces</Card.Title>
			<FilterSelect
				value={node}
				label="Filter by node"
				options={nodeOptions}
				onChange={(v) => (node = v)}
				size="sm"
				class="w-[140px]"
			/>
		</Card.Header>
		{#if q.isLoading}
			<TableSkeleton rows={8} cols={8} />
		{:else if q.error && !q.data}
			<ErrorState error={q.error} onRetry={() => q.refetch()} />
		{:else if rows.length === 0}
			<EmptyState icon={Network} title="No network interfaces" description="Interfaces reported by Proxmox nodes will appear here." />
		{:else}
			<InterfacesTable {rows} />
		{/if}
	</Card.Root>
</div>
