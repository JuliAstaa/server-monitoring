<script lang="ts">
	import { Search } from "@lucide/svelte";
	import { Input } from "#lib/components/ui/input/index.js";
	import { cn } from "#lib/utils.js";

	interface Props {
		value: string;
		placeholder: string;
		label: string;
		oninput?: () => void;
		class?: string;
	}
	let { value = $bindable(), placeholder, label, oninput, class: className }: Props = $props();
</script>

<div class={cn("relative min-w-[200px] flex-1 sm:max-w-xs", className)}>
	<Search
		class="pointer-events-none absolute top-1/2 left-3 size-4 -translate-y-1/2 text-muted-foreground"
		aria-hidden="true"
	/>
	<Input bind:value {placeholder} class="pl-9" aria-label={label} type="search" {oninput} />
</div>
