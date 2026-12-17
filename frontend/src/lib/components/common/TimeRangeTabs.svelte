<script lang="ts" module>
	import type { TimeRange } from "#lib/api/types.js";
	/** 1h (60×1min), 6h (72×5min), 24h (96×15min), 7d (84×2h). */
	export const RANGES: TimeRange[] = ["1h", "6h", "24h", "7d"];
</script>

<script lang="ts">
	import * as Tabs from "#lib/components/ui/tabs/index.js";

	let { value = $bindable(), onChange }: { value: TimeRange; onChange?: (r: TimeRange) => void } = $props();
</script>

<Tabs.Root
	{value}
	onValueChange={(v) => {
		value = v as TimeRange;
		onChange?.(v as TimeRange);
	}}
>
	<Tabs.List aria-label="Time range">
		{#each RANGES as r (r)}
			<Tabs.Trigger value={r} class="tabular">{r}</Tabs.Trigger>
		{/each}
	</Tabs.List>
</Tabs.Root>
