<script lang="ts">
	import type { Snippet } from "svelte";
	import { SearchX } from "@lucide/svelte";
	import type { LucideIcon } from "@lucide/svelte";
	import { cn } from "#lib/utils.js";

	interface Props {
		icon?: LucideIcon;
		title: string;
		description?: string;
		action?: Snippet;
		compact?: boolean;
		class?: string;
	}
	let { icon: Icon = SearchX, title, description, action, compact = false, class: className }: Props = $props();
</script>

<div class={cn("flex flex-col items-center justify-center text-center", compact ? "gap-2 py-8" : "gap-3 py-14", className)}>
	<div class="flex size-11 items-center justify-center rounded-xl border border-border bg-surface-muted text-muted-foreground">
		<Icon class="size-5" aria-hidden="true" />
	</div>
	<div class="max-w-sm">
		<p class="text-[14px] font-medium text-foreground">{title}</p>
		{#if description}<p class="mt-1 text-[13px] text-muted-foreground">{description}</p>{/if}
	</div>
	{@render action?.()}
</div>
