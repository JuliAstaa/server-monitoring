<script lang="ts">
	import { FlaskConical } from "@lucide/svelte";
	import { useQueryClient } from "@tanstack/svelte-query";
	import { mock, SCENARIOS } from "#lib/state/mock-controls.svelte.js";

	const qc = useQueryClient();
	const scenario = $derived(SCENARIOS.find((x) => x.id === mock.scenario));
</script>

{#if mock.enabled && !mock.isDefault}
	<div
		class="flex items-center gap-2 border-b border-border bg-surface-muted px-4 py-1.5 text-[12px] text-muted-foreground sm:px-6 lg:px-8"
	>
		<FlaskConical class="size-3.5" aria-hidden="true" />
		Previewing scenario: <span class="font-medium text-foreground">{scenario?.label}</span>
		{#if mock.failOperations}<span>· power actions will fail</span>{/if}
		<button class="ml-auto cursor-pointer font-medium text-primary hover:underline" onclick={() => mock.reset(qc)}>
			Reset
		</button>
	</div>
{/if}
