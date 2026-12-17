<script lang="ts">
	import { ArrowLeft } from "@lucide/svelte";
	let { href, label }: { href: string; label: string } = $props();
</script>

<a
	{href}
	class="inline-flex w-fit items-center gap-1.5 rounded text-[13px] text-muted-foreground hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring/40 focus-visible:outline-none"
>
	<ArrowLeft class="size-3.5" aria-hidden="true" />
	{label}
</a>
