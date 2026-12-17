<script lang="ts">
	import type { Snippet } from "svelte";
	import type { MetricPoint, TimeRange } from "#lib/api/types.js";
	import * as Card from "#lib/components/ui/card/index.js";
	import { Skeleton } from "#lib/components/ui/skeleton/index.js";
	import ChartLegend from "#lib/components/charts/ChartLegend.svelte";
	import Sparkline from "#lib/components/charts/Sparkline.svelte";
	import type { SeriesDef } from "#lib/components/charts/series.js";
	import { errorCopy } from "#lib/components/common/error-copy.js";

	interface QueryLike {
		data?: MetricPoint[];
		isLoading: boolean;
		error: unknown;
	}

	/** Overview utilization card: current value, caption, and a sparkline of the selected range. */
	interface Props {
		title: string;
		value: string;
		caption: string;
		loading: boolean;
		metrics: QueryLike;
		range: TimeRange;
		series: SeriesDef[];
		format: (v: number) => string;
		domain?: [number, number];
		action?: Snippet;
	}
	let { title, value, caption, loading, metrics, range, series, format, domain, action }: Props = $props();
</script>

<Card.Root class="flex min-w-0 flex-col">
	<Card.Header class="pb-1">
		<div class="min-w-0">
			<Card.Title class="text-[13px] font-normal text-muted-foreground">{title}</Card.Title>
			{#if loading}
				<Skeleton class="mt-2 h-7 w-20" />
				<Skeleton class="mt-2 h-3 w-32" />
			{:else}
				<div class="tabular mt-1 text-metric font-semibold tracking-[-0.01em]">{value}</div>
				<div class="truncate text-[12px] text-muted-foreground">{caption}</div>
			{/if}
		</div>
		{@render action?.()}
	</Card.Header>
	<Card.Content class="mt-auto pb-4">
		{#if series.length > 1}
			<ChartLegend {series} class="mb-1" />
		{/if}
		{#if metrics.isLoading}
			<Skeleton class="h-24 w-full" />
		{:else if metrics.error}
			<div
				class="flex h-16 items-center justify-center rounded-lg bg-surface-muted text-[12px] text-muted-foreground"
			>
				{errorCopy(metrics.error).title}
			</div>
		{:else if !metrics.data?.length}
			<div
				class="flex h-16 items-center justify-center rounded-lg bg-surface-muted text-[12px] text-muted-foreground"
			>
				No historical metrics
			</div>
		{:else}
			<Sparkline
				data={metrics.data}
				{series}
				{format}
				{range}
				{domain}
				height={series.length > 1 ? 96 : 120}
			/>
		{/if}
	</Card.Content>
</Card.Root>
