<script lang="ts">
	import { createSettingsQuery } from "#lib/queries/index.js";

	/** Browser tab title: "<page> · <display name from Settings › General>". */
	let { title }: { title: string } = $props();

	const settings = createSettingsQuery();
	const app = $derived(settings.data?.general.displayName.trim() || "Calm Infrastructure");
</script>

<svelte:head><title>{title ? `${title} · ${app}` : app}</title></svelte:head>
