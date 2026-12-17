<script lang="ts">
	import { ChevronRight, HeartPulse, ShieldCheck } from "@lucide/svelte";
	import type { ClusterSummary } from "#lib/api/types.js";
	import * as Card from "#lib/components/ui/card/index.js";
	import StatusLabel from "#lib/components/common/StatusLabel.svelte";
	import { healthSpec } from "#lib/components/common/status.js";
	import { cn } from "#lib/utils.js";

	/** Sixth summary card: overall level plus an expandable list of issues that link to the resource. */
	let { health }: { health: ClusterSummary["health"] } = $props();

	const spec = $derived(healthSpec(health.level));
	const crit = $derived(health.issues.filter((i) => i.level === "critical").length);
	const warn = $derived(health.issues.length - crit);
	const tile = $derived(
		health.level === "healthy"
			? "bg-success/10 text-success"
			: health.level === "warning"
				? "bg-warning/12 text-warning"
				: health.level === "critical"
					? "bg-danger/10 text-danger"
					: "bg-foreground/[0.05] text-unknown"
	);
</script>

<Card.Root class="flex flex-col gap-3 p-4">
	<div class="flex items-center justify-between gap-2">
		<span class="text-[13px] text-muted-foreground">Infrastructure health</span>
		<span class={cn("flex size-7 items-center justify-center rounded-lg", tile)}>
			{#if health.level === "healthy"}
				<ShieldCheck class="size-4" aria-hidden="true" />
			{:else}
				<HeartPulse class="size-4" aria-hidden="true" />
			{/if}
		</span>
	</div>
	<div class="flex h-[34px] items-center">
		<StatusLabel {spec} subtle class="text-[20px] font-semibold [&>svg]:size-5" />
	</div>
	{#if health.issues.length === 0}
		<div class="text-[12px] text-muted-foreground">No issues detected</div>
	{:else}
		<details class="group text-[12px]">
			<summary
				class="flex cursor-pointer list-none flex-wrap items-center gap-x-1 rounded whitespace-nowrap text-muted-foreground hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring/40 focus-visible:outline-none [&::-webkit-details-marker]:hidden"
			>
				{#if crit > 0}<span class="text-danger">{crit} critical</span>{/if}
				{#if crit > 0 && warn > 0}<span aria-hidden="true">·</span>{/if}
				{#if warn > 0}<span>{warn} warning{warn > 1 ? "s" : ""}</span>{/if}
				<ChevronRight class="size-3.5 transition-transform group-open:rotate-90" aria-hidden="true" />
			</summary>
			<ul class="mt-2 flex flex-col gap-1.5">
				{#each health.issues as i (i.id)}
					<li>
						<a href={i.href ?? "#"} class="flex items-center gap-1.5 hover:text-primary">
							<span
								class={cn("size-1.5 shrink-0 rounded-full", i.level === "critical" ? "bg-danger" : "bg-warning")}
								aria-hidden="true"
							></span>
							<span class="sr-only">{i.level === "critical" ? "Critical:" : "Warning:"}</span>
							<span class="truncate">{i.title}</span>
							<span class="ml-auto shrink-0 font-mono text-[11px] text-muted-foreground">{i.resource}</span>
						</a>
					</li>
				{/each}
			</ul>
		</details>
	{/if}
</Card.Root>
