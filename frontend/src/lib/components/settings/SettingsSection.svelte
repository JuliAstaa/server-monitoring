<script lang="ts">
	import type { Snippet } from "svelte";
	import * as Card from "#lib/components/ui/card/index.js";

	/** Card with a title row and divided form rows. */
	interface Props {
		title: string;
		description: string;
		action?: Snippet;
		children: Snippet;
	}
	let { title, description, action, children }: Props = $props();
</script>

<Card.Root class="overflow-hidden">
	<div class="flex flex-wrap items-center justify-between gap-3 border-b border-border px-6 py-5">
		<div>
			<h2 class="text-section font-semibold">{title}</h2>
			<p class="mt-0.5 text-[13px] text-muted-foreground">{description}</p>
		</div>
		{@render action?.()}
	</div>
	<div class="divide-y divide-border px-6">{@render children()}</div>
</Card.Root>
