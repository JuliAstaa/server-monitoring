<script lang="ts">
	import { Tooltip } from "layerchart";
	import type { MetricPoint, TimeRange } from "#lib/api/types.js";
	import { formatTooltipTime } from "#lib/format.js";
	import type { SeriesDef } from "./series.js";

	interface Props {
		series: SeriesDef[];
		range: TimeRange;
		format: (v: number) => string;
	}
	let { series, range, format }: Props = $props();
</script>

<Tooltip.Root variant="none" xOffset={12} yOffset={12}>
	{#snippet children({ data }: { data: MetricPoint })}
		<div class="min-w-36 rounded-lg border border-border bg-surface px-3 py-2 shadow-pop">
			<div class="mb-1.5 text-[12px] text-muted-foreground">{formatTooltipTime(Number(data.t), range)}</div>
			{#each series as s (s.key)}
				{@const v = data[s.key]}
				{#if v != null && Number.isFinite(v)}
					<div class="flex items-center justify-between gap-4 text-[12px]">
						<span class="flex items-center gap-1.5 text-foreground/80">
							<span class="block h-0.5 w-3 rounded-full" style:background={s.color}></span>
							{s.label}
						</span>
						<span class="tabular font-medium text-foreground">{format(Number(v))}</span>
					</div>
				{/if}
			{/each}
		</div>
	{/snippet}
</Tooltip.Root>
