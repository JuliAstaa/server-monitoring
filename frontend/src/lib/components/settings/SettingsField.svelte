<script lang="ts">
	import type { Snippet } from "svelte";

	/** Form row: label + description on the left, control on the right (stacked on mobile). */
	interface Props {
		label: string;
		description?: string;
		/** id of the control; links the label to it. */
		for?: string;
		error?: string;
		children: Snippet;
	}
	let { label, description, for: htmlFor, error, children }: Props = $props();
</script>

<div class="grid gap-3 py-5 md:grid-cols-[minmax(0,1fr)_minmax(0,320px)] md:items-center md:gap-8">
	<div>
		{#if htmlFor}
			<label for={htmlFor} class="text-[13px] font-medium">{label}</label>
		{:else}
			<p class="text-[13px] font-medium">{label}</p>
		{/if}
		{#if description}<p class="mt-0.5 text-[12px] text-muted-foreground">{description}</p>{/if}
		{#if error}<p class="mt-1 text-[12px] text-danger" role="alert">{error}</p>{/if}
	</div>
	<div class="flex min-w-0 md:justify-end">{@render children()}</div>
</div>
