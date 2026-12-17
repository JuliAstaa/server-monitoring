<script lang="ts">
	import * as Select from "#lib/components/ui/select/index.js";
	import { cn } from "#lib/utils.js";

	/** Single-value toolbar filter. The trigger shows the selected option's label. */
	export interface FilterOption {
		value: string;
		label: string;
	}
	interface Props {
		value: string;
		options: FilterOption[];
		label: string;
		onChange: (v: string) => void;
		class?: string;
		size?: "sm" | "default";
	}
	let { value, options, label, onChange, class: className, size = "default" }: Props = $props();

	const current = $derived(options.find((o) => o.value === value)?.label ?? options[0]?.label ?? "");
</script>

<Select.Root type="single" {value} onValueChange={onChange}>
	<Select.Trigger class={cn("w-[150px]", className)} {size} aria-label={label}>
		<span class="truncate">{current}</span>
	</Select.Trigger>
	<Select.Content>
		{#each options as o (o.value)}
			<Select.Item value={o.value} label={o.label}>{o.label}</Select.Item>
		{/each}
	</Select.Content>
</Select.Root>
