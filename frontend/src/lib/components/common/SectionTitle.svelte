<script lang="ts">
	import type { Snippet } from "svelte";
	let { children, action }: { children: Snippet; action?: Snippet } = $props();
</script>

<div class="mb-3 flex items-center justify-between gap-3">
	<h2 class="text-section font-semibold">{@render children()}</h2>
	{@render action?.()}
</div>
