<script lang="ts">
	import type { Snippet } from "svelte";
	import { ArrowDownRight, ArrowUpRight, Minus } from "@lucide/svelte";
	import type { LucideIcon } from "@lucide/svelte";
	import * as Card from "#lib/components/ui/card/index.js";
	import { cn } from "#lib/utils.js";

	interface Props {
		icon: LucideIcon;
		label: string;
		/** Main metric; a snippet when it needs markup (e.g. a status label). */
		value: string | number | Snippet;
		/** Supporting line; ignored when `trend` is set. */
		sub?: string | Snippet;
		trend?: number;
		trendLabel?: string;
		accent?: "success" | "warning" | "danger" | "neutral";
		class?: string;
		children?: Snippet;
	}
	let {
		icon: Icon,
		label,
		value,
		sub,
		trend,
		trendLabel = "vs 24h ago",
		accent = "neutral",
		class: className,
		children,
	}: Props = $props();

	const ACCENT = {
		success: "bg-success/10 text-success",
		warning: "bg-warning/12 text-warning",
		danger: "bg-danger/10 text-danger",
		neutral: "bg-primary/10 text-primary",
	};
</script>

<Card.Root class={cn("flex flex-col gap-3 p-4", className)}>
	<div class="flex items-center justify-between gap-2">
		<span class="text-[13px] text-muted-foreground">{label}</span>
		<span class={cn("flex size-7 items-center justify-center rounded-lg", ACCENT[accent])}>
			<Icon class="size-4" aria-hidden="true" />
		</span>
	</div>
	<div class="text-metric tabular font-semibold tracking-[-0.01em]">
		{#if typeof value === "function"}{@render value()}{:else}{value}{/if}
	</div>
	<div class="flex min-h-4 items-center gap-1.5 text-[12px] text-muted-foreground">
		{#if trend !== undefined}
			<span class="inline-flex items-center gap-0.5 font-medium text-foreground/70">
				{#if trend > 0}<ArrowUpRight class="size-3.5" aria-hidden="true" />{:else if trend < 0}<ArrowDownRight
						class="size-3.5"
						aria-hidden="true"
					/>{:else}<Minus class="size-3.5" aria-hidden="true" />{/if}
				{trend > 0 ? `+${trend}` : trend}
			</span>
			<span>{trendLabel}</span>
		{:else if typeof sub === "function"}
			{@render sub()}
		{:else if sub}
			{sub}
		{/if}
	</div>
	{@render children?.()}
</Card.Root>
