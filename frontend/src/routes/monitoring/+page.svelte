<script lang="ts">
	import PageTitle from "#lib/components/common/PageTitle.svelte";
	import type { TimeRange } from "#lib/api/types.js";
	import ChartCard from "#lib/components/charts/ChartCard.svelte";
	import MetricChart from "#lib/components/charts/MetricChart.svelte";
	import type { SeriesDef } from "#lib/components/charts/series.js";
	import PageHeader from "#lib/components/common/PageHeader.svelte";
	import TimeRangeTabs from "#lib/components/common/TimeRangeTabs.svelte";
	import ActiveAlerts from "#lib/components/monitoring/ActiveAlerts.svelte";
	import TopConsumers from "#lib/components/monitoring/TopConsumers.svelte";
	import { formatBytes, formatPct, formatRate, ratio } from "#lib/format.js";
	import { createClusterMetricsQuery, createInstancesQuery, createSummaryQuery } from "#lib/queries/index.js";

	let range = $state<TimeRange>("24h");

	const metrics = createClusterMetricsQuery(() => range);
	const summary = createSummaryQuery();
	const instances = createInstancesQuery();
	const s = $derived(summary.data);

	const H = 240;
	const CPU: SeriesDef[] = [{ key: "cpu", label: "CPU", color: "var(--chart-1)" }];
	const MEM: SeriesDef[] = [{ key: "memory", label: "Memory", color: "var(--chart-1)" }];
	const NET: SeriesDef[] = [
		{ key: "netIn", label: "Incoming", color: "var(--chart-1)" },
		{ key: "netOut", label: "Outgoing", color: "var(--chart-2)" },
	];
	const DISK: SeriesDef[] = [
		{ key: "diskRead", label: "Read", color: "var(--chart-1)" },
		{ key: "diskWrite", label: "Write", color: "var(--chart-2)" },
	];
	const pct = (v: number) => formatPct(v);
</script>

<PageTitle title="Monitoring" />

<div class="flex flex-col gap-6">
	<PageHeader title="Monitoring" description="Cluster-wide performance history from Prometheus and the Proxmox API.">
		{#snippet actions()}<TimeRangeTabs bind:value={range} />{/snippet}
	</PageHeader>

	<div class="grid gap-4 lg:grid-cols-2">
		<ChartCard
			title="CPU utilization"
			query={metrics}
			value={s ? formatPct(s.cpu.usage) : undefined}
			caption={s ? `now · ${s.cpu.cores} cores` : undefined}
			height={H}
		>
			{#snippet chart(d)}
				<MetricChart data={d} {range} height={H} series={CPU} format={pct} kind="ratio" />
			{/snippet}
		</ChartCard>
		<ChartCard
			title="Memory utilization"
			query={metrics}
			value={s ? formatPct(ratio(s.memory.used, s.memory.total)) : undefined}
			caption={s ? `now · ${formatBytes(s.memory.used)} of ${formatBytes(s.memory.total)}` : undefined}
			height={H}
		>
			{#snippet chart(d)}
				<MetricChart data={d} {range} height={H} series={MEM} format={pct} kind="ratio" />
			{/snippet}
		</ChartCard>
		<ChartCard
			title="Network traffic"
			query={metrics}
			value={s ? formatRate(s.network.in + s.network.out) : undefined}
			caption="now, guest traffic"
			height={H}
		>
			{#snippet chart(d)}
				<MetricChart data={d} {range} height={H} series={NET} format={formatRate} />
			{/snippet}
		</ChartCard>
		<ChartCard title="Disk I/O" query={metrics} caption="Read and write throughput, all nodes" height={H}>
			{#snippet chart(d)}
				<MetricChart data={d} {range} height={H} series={DISK} format={formatRate} />
			{/snippet}
		</ChartCard>
	</div>

	<div class="grid gap-4 xl:grid-cols-3">
		<div class="min-w-0 xl:col-span-2"><TopConsumers {instances} /></div>
		<ActiveAlerts {summary} />
	</div>
</div>
