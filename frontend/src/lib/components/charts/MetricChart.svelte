<script lang="ts">
	import { ChartLine } from "@lucide/svelte";
	import { AreaChart } from "layerchart";
	import { scaleTime } from "d3-scale";
	import { curveMonotoneX } from "d3-shape";
	import type { MetricPoint, TimeRange } from "#lib/api/types.js";
	import { formatTick } from "#lib/format.js";
	import EmptyState from "#lib/components/common/EmptyState.svelte";
	import ChartLegend from "./ChartLegend.svelte";
	import MetricTooltip from "./MetricTooltip.svelte";
	import { byteTicks, RATIO_TICKS, type SeriesDef } from "./series.js";

	interface Props {
		data: MetricPoint[];
		series: SeriesDef[];
		range: TimeRange;
		/** Formats values for the y axis (non-ratio) and the tooltip. */
		format: (v: number) => string;
		height?: number;
		/** "ratio" fixes the axis to 0–100% so percentages are never auto-zoomed into drama. */
		kind?: "ratio" | "bytes";
		showLegend?: boolean;
		/** Wider x-tick spacing for small charts. */
		compact?: boolean;
	}
	let { data, series, range, format, height = 220, kind = "bytes", showLegend, compact = false }: Props = $props();

	// A source can answer with points that lack this chart's fields (e.g. Proxmox RRD has
	// no node disk I/O): that is "no data", not a flat zero line.
	const hasValues = $derived(data.some((p) => series.some((s) => p[s.key] != null)));
	const isRatio = $derived(kind === "ratio");
	const legend = $derived(showLegend ?? series.length > 1);
	const ticks = $derived(isRatio ? RATIO_TICKS : byteTicks(data, series));
	const yDomain = $derived<[number, number]>(ticks ? [0, ticks[ticks.length - 1]] : [0, 1]);
	const chartSeries = $derived(series.map((s) => ({ key: s.key, label: s.label, color: s.color })));
	const yFormat = (v: number) => (isRatio ? `${Math.round(v * 100)}%` : format(v));
</script>

{#if !hasValues}
	<div style:min-height={`${height}px`} class="flex items-center justify-center">
		<EmptyState
			icon={ChartLine}
			title="No historical metrics"
			description="The metrics source has no data for this chart."
			compact
		/>
	</div>
{:else}
<div class="flex min-w-0 flex-col gap-2">
	{#if legend}<ChartLegend {series} />{/if}
	<div class="w-full min-w-0" style:height={`${height}px`}>
		<AreaChart
			{data}
			x="t"
			xScale={scaleTime()}
			{yDomain}
			yNice={false}
			series={chartSeries}
			seriesLayout="overlap"
			padding={{ left: isRatio ? 40 : 68, bottom: 28, top: 6, right: 4 }}
			rule={false}
			grid={{ x: false, y: { class: "stroke-chart-grid" }, yTicks: ticks }}
			props={{
				area: {
					curve: curveMonotoneX,
					fillOpacity: series.length > 1 ? 0.05 : 0.09,
					line: { strokeWidth: 2 },
					motion: "none",
				},
				xAxis: {
					format: (t: Date) => formatTick(+t, range),
					tickMarks: false,
					tickSpacing: compact ? 130 : 110,
					// layerchart's default drop is 6px; 10px keeps time labels clear of the "0%" / "0 B/s" y label.
					tickLabelProps: { class: "fill-muted-foreground text-[11px] tabular", dy: 10 },
				},
				yAxis: {
					ticks,
					format: yFormat,
					tickMarks: false,
					tickLabelProps: { class: "fill-muted-foreground text-[11px] tabular" },
				},
				highlight: {
					points: { r: 4, strokeWidth: 2, class: "stroke-surface" },
					lines: { class: "stroke-muted-foreground [stroke-dasharray:3_3]" },
				},
			}}
		>
			{#snippet tooltip()}
				<MetricTooltip {series} {range} {format} />
			{/snippet}
		</AreaChart>
	</div>
</div>
{/if}
