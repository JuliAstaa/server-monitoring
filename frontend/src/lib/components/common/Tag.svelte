<script lang="ts">
	import type { Snippet } from "svelte";
	let { children }: { children: Snippet } = $props();
</script>

<span class="inline-flex rounded-md border border-border px-1.5 py-px text-[11px] text-foreground/70">{@render children()}</span>
