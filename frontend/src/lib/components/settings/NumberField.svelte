<script lang="ts">
	import { Input } from "#lib/components/ui/input/index.js";
	import { cn } from "#lib/utils.js";

	interface Props {
		id: string;
		value: number;
		suffix?: string;
		min?: number;
		max?: number;
		invalid?: boolean;
	}
	let { id, value = $bindable(), suffix, min, max, invalid = false }: Props = $props();
</script>

<div class="relative w-full md:w-36">
	<Input
		{id}
		type="number"
		inputmode="numeric"
		{min}
		{max}
		bind:value
		aria-invalid={invalid || undefined}
		class={cn("tabular", suffix && "pr-12")}
	/>
	{#if suffix}
		<span class="pointer-events-none absolute top-1/2 right-3 -translate-y-1/2 text-[12px] text-muted-foreground">
			{suffix}
		</span>
	{/if}
</div>
