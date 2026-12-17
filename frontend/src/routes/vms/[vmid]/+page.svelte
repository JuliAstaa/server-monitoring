<script lang="ts">
	import { page } from "$app/state";
	import InstanceDetailView from "#lib/components/instances/detail/InstanceDetailView.svelte";

	// Undefined for a moment while navigating away to a route without [vmid].
	const raw = $derived(page.params.vmid);
</script>

{#if raw !== undefined}
	{#key raw}
		<InstanceDetailView type="qemu" vmid={Number(raw)} />
	{/key}
{/if}
