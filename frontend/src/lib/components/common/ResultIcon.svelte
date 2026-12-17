<script lang="ts">
	import { CircleCheck, CircleX, Info, TriangleAlert } from "@lucide/svelte";
	import type { ActivityResult } from "#lib/api/types.js";
	import { cn } from "#lib/utils.js";
	import { resultSpec, TONE_TEXT } from "./status.js";

	let { result, class: className }: { result: ActivityResult; class?: string } = $props();

	const spec = $derived(resultSpec(result));
	const Icon = $derived(
		result === "success" ? CircleCheck : result === "failed" ? CircleX : result === "warning" ? TriangleAlert : Info
	);
</script>

<Icon aria-label={spec.label} class={cn("size-4 shrink-0", TONE_TEXT[spec.tone], className)} />
