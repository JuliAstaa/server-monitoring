<script lang="ts">
	import { untrack } from "svelte";
	import type { TimeRange } from "#lib/api/types.js";
	import ChartCard from "#lib/components/charts/ChartCard.svelte";
	import MetricChart from "#lib/components/charts/MetricChart.svelte";
	import type { SeriesDef } from "#lib/components/charts/series.js";
	import SectionTitle from "#lib/components/common/SectionTitle.svelte";
	import TimeRangeTabs from "#lib/components/common/TimeRangeTabs.svelte";
	import { formatPct, formatRate } from "#lib/format.js";
	import { createNodeMetricsQuery } from "#lib/queries/index.js";

	let { node, online }: { node: string; online: boolean } = $props();

	let range = $state<TimeRange>("6h");
	// The parent remounts this component (via {#key}) when the target changes, so the query
	// identity is captured once. Reading props inside the getters would race route teardown.
	const nodeName = untrack(() => node);
	const metrics = createNodeMetricsQuery(
		() => nodeName,
		() => range
	);
	const empty = $derived(online ? undefined : "No metrics while the node is offline.");
	const pct = (v: number) => formatPct(v);
	const CHARTS: { title: string; series: SeriesDef[]; ratio: boolean }[] = [
		{ title: "CPU utilization", series: [{ key: "cpu", label: "CPU", color: "var(--chart-1)" }], ratio: true },
		{ title: "Memory utilization", series: [{ key: "memory", label: "Memory", color: "var(--chart-1)" }], ratio: true },
		{
			title: "Network traffic",
			series: [
				{ key: "netIn", label: "Incoming", color: "var(--chart-1)" },
				{ key: "netOut", label: "Outgoing", color: "var(--chart-2)" },
			],
			ratio: false,
		},
		{
			title: "Disk I/O",
			series: [
				{ key: "diskRead", label: "Read", color: "var(--chart-1)" },
				{ key: "diskWrite", label: "Write", color: "var(--chart-2)" },
			],
			ratio: false,
		},
	];
</script>

<section aria-label="Performance">
	<SectionTitle>
		Performance
		{#snippet action()}<TimeRangeTabs bind:value={range} />{/snippet}
	</SectionTitle>
	<div class="grid gap-4 lg:grid-cols-2">
		{#each CHARTS as c (c.title)}
			<ChartCard title={c.title} query={metrics} emptyDescription={empty}>
				{#snippet chart(d)}
					<MetricChart
						data={d}
						{range}
						series={c.series}
						format={c.ratio ? pct : formatRate}
						kind={c.ratio ? "ratio" : "bytes"}
					/>
				{/snippet}
			</ChartCard>
		{/each}
	</div>
</section>
