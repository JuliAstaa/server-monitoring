<script lang="ts">
	import { untrack } from "svelte";
	import type { InstanceDetail, TimeRange } from "#lib/api/types.js";
	import * as Tabs from "#lib/components/ui/tabs/index.js";
	import ChartCard from "#lib/components/charts/ChartCard.svelte";
	import MetricChart from "#lib/components/charts/MetricChart.svelte";
	import type { SeriesDef } from "#lib/components/charts/series.js";
	import SectionTitle from "#lib/components/common/SectionTitle.svelte";
	import TimeRangeTabs from "#lib/components/common/TimeRangeTabs.svelte";
	import { formatBytes, formatPct, formatRate } from "#lib/format.js";
	import { createInstanceMetricsQuery } from "#lib/queries/index.js";

	let { inst }: { inst: InstanceDetail } = $props();

	let range = $state<TimeRange>("1h");
	let diskView = $state<"usage" | "io">("usage");
	// The parent remounts this component (via {#key}) when the target changes, so the query
	// identity is captured once. Reading props inside the getters would race route teardown.
	const id = untrack(() => ({ type: inst.type, vmid: inst.vmid }));
	const metrics = createInstanceMetricsQuery(
		() => id.type,
		() => id.vmid,
		() => range
	);

	const isLxc = $derived(inst.type === "lxc");
	const empty = $derived(
		inst.status === "unknown" ? `No metrics while node ${inst.node} is offline.` : undefined
	);
	const pct = (v: number) => formatPct(v);
	const pct1 = (v: number) => formatPct(v, 1);
	const CPU: SeriesDef[] = [{ key: "cpu", label: "CPU", color: "var(--chart-1)" }];
	const MEM: SeriesDef[] = [{ key: "memory", label: "Memory", color: "var(--chart-1)" }];
	const DISK: SeriesDef[] = [{ key: "disk", label: "Used", color: "var(--chart-1)" }];
	const NET: SeriesDef[] = [
		{ key: "netIn", label: "Incoming", color: "var(--chart-1)" },
		{ key: "netOut", label: "Outgoing", color: "var(--chart-2)" },
	];
	const IO: SeriesDef[] = [
		{ key: "diskRead", label: "Read", color: "var(--chart-1)" },
		{ key: "diskWrite", label: "Write", color: "var(--chart-2)" },
	];
</script>

<section aria-label="Performance">
	<SectionTitle>
		Performance
		{#snippet action()}<TimeRangeTabs bind:value={range} />{/snippet}
	</SectionTitle>
	<div class="grid gap-4 lg:grid-cols-2">
		<ChartCard title="CPU utilization" query={metrics} emptyDescription={empty} caption={`${inst.cpu.cores} vCPU`}>
			{#snippet chart(d)}<MetricChart data={d} {range} series={CPU} format={pct} kind="ratio" />{/snippet}
		</ChartCard>
		<ChartCard title="Memory utilization" query={metrics} emptyDescription={empty} caption={`${formatBytes(inst.memory.total)} allocated`}>
			{#snippet chart(d)}<MetricChart data={d} {range} series={MEM} format={pct} kind="ratio" />{/snippet}
		</ChartCard>
		<ChartCard title="Network traffic" query={metrics} emptyDescription={empty} caption="Incoming and outgoing">
			{#snippet chart(d)}<MetricChart data={d} {range} series={NET} format={formatRate} />{/snippet}
		</ChartCard>
		<ChartCard
			title={isLxc ? "Root filesystem" : "Disk"}
			query={metrics}
			emptyDescription={empty}
			caption={diskView === "usage" ? `${formatBytes(inst.disk.total)} capacity` : "Read and write throughput"}
		>
			{#snippet action()}
				<Tabs.Root bind:value={diskView}>
					<Tabs.List aria-label="Disk chart">
						<Tabs.Trigger value="usage">Usage</Tabs.Trigger>
						<Tabs.Trigger value="io">I/O</Tabs.Trigger>
					</Tabs.List>
				</Tabs.Root>
			{/snippet}
			{#snippet chart(d)}
				{#if diskView === "usage"}
					<MetricChart data={d} {range} series={DISK} format={pct1} kind="ratio" />
				{:else}
					<MetricChart data={d} {range} series={IO} format={formatRate} />
				{/if}
			{/snippet}
		</ChartCard>
	</div>
</section>
