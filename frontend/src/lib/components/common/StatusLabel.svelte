<script lang="ts">
	import { CircleCheck, CircleHelp, CircleX, Info, LoaderCircle, TriangleAlert } from "@lucide/svelte";
	import { cn } from "#lib/utils.js";
	import StatusDot from "./StatusDot.svelte";
	import { TONE_TEXT, type StatusSpec } from "./status.js";

	interface Props {
		spec: StatusSpec;
		/** Without the tinted pill background. */
		subtle?: boolean;
		class?: string;
	}
	let { spec, subtle = false, class: className }: Props = $props();

	const PILL: Record<string, string> = {
		success: "bg-success/10",
		danger: "bg-danger/10",
		warning: "bg-warning/12",
		unknown: "bg-foreground/[0.05]",
		neutral: "bg-foreground/[0.05]",
		info: "bg-primary/10",
	};
</script>

<span
	class={cn(
		"inline-flex items-center gap-1.5 text-[12px] font-medium whitespace-nowrap",
		!subtle && "rounded-md px-1.5 py-0.5",
		!subtle && PILL[spec.tone],
		TONE_TEXT[spec.tone],
		className
	)}
>
	{#if spec.marker === "dot"}
		<StatusDot tone={spec.tone} />
	{:else if spec.marker === "ring"}
		<StatusDot tone={spec.tone} hollow />
	{:else if spec.marker === "warn"}
		<TriangleAlert class="size-3.5" aria-hidden="true" />
	{:else if spec.marker === "crit"}
		<CircleX class="size-3.5" aria-hidden="true" />
	{:else if spec.marker === "ok"}
		<CircleCheck class="size-3.5" aria-hidden="true" />
	{:else if spec.marker === "info"}
		<Info class="size-3.5" aria-hidden="true" />
	{:else if spec.marker === "spin"}
		<LoaderCircle class="size-3.5 animate-spin" aria-hidden="true" />
	{:else}
		<CircleHelp class="size-3.5" aria-hidden="true" />
	{/if}
	{spec.label}
</span>
