<script lang="ts">
	import type { LucideIcon } from "@lucide/svelte";
	import * as Card from "#lib/components/ui/card/index.js";
	import UsageBar from "./UsageBar.svelte";

	/** Compact resource card for detail pages. `bar` adds a usage meter when the value is a ratio. */
	interface Props {
		icon: LucideIcon;
		label: string;
		value: string;
		sub: string;
		bar?: number;
	}
	let { icon: Icon, label, value, sub, bar }: Props = $props();
</script>

<Card.Root class="flex min-w-0 flex-col gap-2 p-4">
	<div class="flex items-center gap-2 text-[13px] text-muted-foreground">
		<Icon class="size-4" aria-hidden="true" />
		{label}
	</div>
	<div class="tabular text-[22px] font-semibold tracking-[-0.01em]">{value}</div>
	{#if bar !== undefined}<UsageBar value={bar} label={`${label} usage`} />{/if}
	<div class="tabular truncate text-[12px] text-muted-foreground" title={sub}>{sub}</div>
</Card.Root>
