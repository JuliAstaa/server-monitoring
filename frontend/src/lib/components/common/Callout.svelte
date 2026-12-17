<script lang="ts">
	import type { Snippet } from "svelte";
	import { TriangleAlert } from "@lucide/svelte";
	import { cn } from "#lib/utils.js";

	/** Inline page-level notice (node offline, unknown status). */
	interface Props {
		tone: "warning" | "danger";
		title: string;
		children: Snippet;
	}
	let { tone, title, children }: Props = $props();
</script>

<div
	role="status"
	class={cn(
		"flex items-start gap-3 rounded-xl border px-4 py-3 text-[13px]",
		tone === "warning" ? "border-warning/30 bg-warning/[0.07]" : "border-danger/25 bg-danger/[0.05]"
	)}
>
	<TriangleAlert
		class={cn("mt-0.5 size-4 shrink-0", tone === "warning" ? "text-warning" : "text-danger")}
		aria-hidden="true"
	/>
	<div>
		<p class={cn("font-medium", tone === "danger" && "text-danger")}>{title}</p>
		<p class="text-foreground/75">{@render children()}</p>
	</div>
</div>
