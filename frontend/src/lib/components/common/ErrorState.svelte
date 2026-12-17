<script lang="ts">
	import { RefreshCw } from "@lucide/svelte";
	import { Button } from "#lib/components/ui/button/index.js";
	import { cn } from "#lib/utils.js";
	import { errorCopy, WARNING_CODES } from "./error-copy.js";

	interface Props {
		error: unknown;
		onRetry?: () => void;
		compact?: boolean;
		class?: string;
	}
	let { error, onRetry, compact = false, class: className }: Props = $props();

	const c = $derived(errorCopy(error));
</script>

<div
	role="alert"
	class={cn("flex flex-col items-center justify-center text-center", compact ? "gap-2 py-8" : "gap-3 py-14", className)}
>
	<div
		class={cn(
			"flex size-11 items-center justify-center rounded-xl",
			WARNING_CODES.has(c.code) ? "bg-warning/12 text-warning" : "bg-danger/10 text-danger"
		)}
	>
		<c.icon class="size-5" aria-hidden="true" />
	</div>
	<div class="max-w-md">
		<p class="text-[14px] font-medium">{c.title}</p>
		<p class="mt-1 text-[13px] text-muted-foreground">{c.hint}</p>
		<p class="mt-2 font-mono text-[12px] break-words text-muted-foreground/90">{c.message}</p>
	</div>
	{#if onRetry}
		<Button size="sm" onclick={onRetry}><RefreshCw /> Try again</Button>
	{/if}
</div>
