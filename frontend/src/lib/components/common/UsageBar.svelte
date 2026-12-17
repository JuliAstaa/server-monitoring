<script lang="ts">
	import { cn } from "#lib/utils.js";
	import { CRIT_RATIO, WARN_RATIO, usageTone } from "./usage.js";

	/** Thin horizontal meter. Color shifts only past thresholds, so the default view stays calm. */
	interface Props {
		value: number;
		warn?: number;
		crit?: number;
		size?: "sm" | "md";
		/** Accessible name, e.g. "CPU usage". */
		label?: string;
		class?: string;
	}
	let { value, warn = WARN_RATIO, crit = CRIT_RATIO, size = "sm", label, class: className }: Props = $props();

	const tone = $derived(usageTone(value, warn, crit));
	const pct = $derived(Math.max(0, Math.min(1, Number.isFinite(value) ? value : 0)) * 100);
</script>

<div
	role="meter"
	aria-label={label}
	aria-valuemin={0}
	aria-valuemax={100}
	aria-valuenow={Math.round(pct)}
	aria-valuetext={`${Math.round(pct)}%`}
	class={cn("w-full overflow-hidden rounded-full bg-foreground/[0.07]", size === "sm" ? "h-1.5" : "h-2", className)}
>
	<div
		class={cn(
			"h-full rounded-full transition-[width] duration-500",
			tone === "danger" ? "bg-danger" : tone === "warning" ? "bg-warning" : "bg-primary"
		)}
		style:width={`${pct}%`}
	></div>
</div>
