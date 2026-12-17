<script lang="ts">
	import { cn } from "#lib/utils.js";
	import { TONE_BG, TONE_TEXT, type Tone } from "./status.js";

	interface Props {
		tone: Tone;
		/** Hollow ring = inactive (e.g. stopped). */
		hollow?: boolean;
		pulse?: boolean;
		class?: string;
	}
	let { tone, hollow = false, pulse = false, class: className }: Props = $props();
</script>

<span aria-hidden="true" class={cn("relative inline-flex size-2 shrink-0", className)}>
	{#if pulse}
		<span class={cn("absolute inset-0 animate-ping rounded-full opacity-40", TONE_BG[tone])}></span>
	{/if}
	<span
		class={cn(
			"relative inline-flex size-2 rounded-full",
			hollow ? cn("border-[1.5px] border-current bg-transparent", TONE_TEXT[tone]) : TONE_BG[tone]
		)}
	></span>
</span>
