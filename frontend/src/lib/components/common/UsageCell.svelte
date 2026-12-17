<script lang="ts">
	import { formatPct } from "#lib/format.js";
	import { cn } from "#lib/utils.js";
	import UsageBar from "./UsageBar.svelte";
	import { CRIT_RATIO, WARN_RATIO, usageTone } from "./usage.js";

	/** Table cell: percentage, meter, and optional absolute value. `muted` renders a dash (e.g. stopped guest). */
	interface Props {
		value: number;
		detail?: string;
		warn?: number;
		crit?: number;
		muted?: boolean;
		label?: string;
	}
	let { value, detail, warn = WARN_RATIO, crit = CRIT_RATIO, muted = false, label }: Props = $props();

	const tone = $derived(usageTone(value, warn, crit));
</script>

{#if muted}
	<span class="text-muted-foreground">–</span>
{:else}
	<div class="flex min-w-[120px] flex-col gap-1">
		<div class="flex items-baseline justify-between gap-2">
			<span
				class={cn(
					"tabular text-[13px]",
					tone === "danger" && "font-medium text-danger",
					tone === "warning" && "font-medium"
				)}>{formatPct(value)}</span
			>
			{#if detail}<span class="tabular text-[12px] text-muted-foreground">{detail}</span>{/if}
		</div>
		<UsageBar {value} {warn} {crit} {label} />
	</div>
{/if}
