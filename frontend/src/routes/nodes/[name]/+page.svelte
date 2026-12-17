<script lang="ts">
	import { page } from "$app/state";
	import NodeDetailView from "#lib/components/nodes/NodeDetailView.svelte";

	// Undefined for a moment while navigating away to a route without [name].
	const name = $derived(page.params.name);
</script>

{#if name !== undefined}
	{#key name}
		<NodeDetailView {name} />
	{/key}
{/if}
