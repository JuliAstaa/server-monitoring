<script lang="ts">
	import type { Snippet } from "svelte";
	import { ChartLine } from "@lucide/svelte";
	import type { MetricPoint } from "#lib/api/types.js";
	import * as Card from "#lib/components/ui/card/index.js";
	import ChartSkeleton from "#lib/components/common/ChartSkeleton.svelte";
	import EmptyState from "#lib/components/common/EmptyState.svelte";
	import ErrorState from "#lib/components/common/ErrorState.svelte";
	import { cn } from "#lib/utils.js";

	/** The subset of a svelte-query result this card needs. */
	interface QueryLike {
		data?: MetricPoint[];
		isLoading: boolean;
		error: unknown;
		refetch: () => unknown;
	}

	interface Props {
		title: string;
		value?: string;
		caption?: string;
		action?: Snippet;
		query: QueryLike;
		height?: number;
		/** Renders the chart once data is available. */
		chart: Snippet<[MetricPoint[]]>;
		emptyDescription?: string;
		class?: string;
	}
	let {
		title,
		value,
		caption,
		action,
		query,
		height = 220,
		chart,
		emptyDescription = "Metrics will appear here once data has been collected for this time range.",
		class: className,
	}: Props = $props();
</script>

<!-- Card frame that owns the loading, error and empty states for one chart. -->
<Card.Root class={cn("min-w-0", className)}>
	<Card.Header>
		<div class="min-w-0">
			<Card.Title>{title}</Card.Title>
			{#if value || caption}
				<div class="mt-1 flex flex-wrap items-baseline gap-x-2">
					{#if value}<span class="tabular text-[20px] font-semibold tracking-[-0.01em]">{value}</span>{/if}
					{#if caption}<span class="text-[12px] text-muted-foreground">{caption}</span>{/if}
				</div>
			{/if}
		</div>
		{@render action?.()}
	</Card.Header>
	<Card.Content>
		{#if query.isLoading}
			<ChartSkeleton {height} />
		{:else if query.error}
			<div style:min-height={`${height}px`} class="flex items-center justify-center">
				<ErrorState error={query.error} onRetry={() => query.refetch()} compact />
			</div>
		{:else if !query.data || query.data.length === 0}
			<div style:min-height={`${height}px`} class="flex items-center justify-center">
				<EmptyState icon={ChartLine} title="No historical metrics" description={emptyDescription} compact />
			</div>
		{:else}
			{@render chart(query.data)}
		{/if}
	</Card.Content>
</Card.Root>
