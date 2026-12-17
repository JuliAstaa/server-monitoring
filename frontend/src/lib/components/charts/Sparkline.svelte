<script lang="ts">
	import { AreaChart } from "layerchart";
	import { scaleTime } from "d3-scale";
	import { curveMonotoneX } from "d3-shape";
	import type { MetricPoint, TimeRange } from "#lib/api/types.js";
	import MetricTooltip from "./MetricTooltip.svelte";
	import type { SeriesDef } from "./series.js";

	/** Small trend chart for summary cards: same hover behaviour, no axes or grid. */
	interface Props {
		data: MetricPoint[];
		series: SeriesDef[];
		range: TimeRange;
		format: (v: number) => string;
		height?: number;
		/** Fixed y domain; ratios pass [0, 1]. */
		domain?: [number, number];
	}
	let { data, series, range, format, height = 56, domain }: Props = $props();

	const chartSeries = $derived(series.map((s) => ({ key: s.key, label: s.label, color: s.color })));
</script>

<div class="w-full min-w-0" style:height={`${height}px`}>
	<AreaChart
		{data}
		x="t"
		xScale={scaleTime()}
		yDomain={domain ?? [0, null]}
		yNice={false}
		series={chartSeries}
		seriesLayout="overlap"
		padding={{ top: 4, bottom: 1, left: 0, right: 0 }}
		axis={false}
		grid={false}
		rule={false}
		props={{
			area: {
				curve: curveMonotoneX,
				fillOpacity: series.length > 1 ? 0.04 : 0.09,
				line: { strokeWidth: 2 },
				motion: "none",
			},
			highlight: {
				points: { r: 3.5, strokeWidth: 2, class: "stroke-surface" },
				lines: { class: "stroke-muted-foreground [stroke-dasharray:3_3]" },
			},
		}}
	>
		{#snippet tooltip()}
			<MetricTooltip {series} {range} {format} />
		{/snippet}
	</AreaChart>
</div>
