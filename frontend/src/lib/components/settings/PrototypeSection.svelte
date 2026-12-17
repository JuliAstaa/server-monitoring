<script lang="ts">
	import { useQueryClient } from "@tanstack/svelte-query";
	import { Switch } from "#lib/components/ui/switch/index.js";
	import { mock, SCENARIOS } from "#lib/state/mock-controls.svelte.js";
	import { cn } from "#lib/utils.js";
	import SettingsField from "./SettingsField.svelte";
	import SettingsSection from "./SettingsSection.svelte";

	/** Mock mode only: the same controls as the connection menu, laid out as cards. */
	const qc = useQueryClient();
</script>

<SettingsSection
	title="Prototype scenarios"
	description="Preview loading, empty and error states with mock data. Not part of the production app."
>
	<div class="grid gap-2 py-5 sm:grid-cols-2">
		{#each SCENARIOS as s (s.id)}
			{@const active = mock.scenario === s.id}
			<button
				type="button"
				onclick={() => mock.setScenario(s.id, qc)}
				aria-pressed={active}
				class={cn(
					"cursor-pointer rounded-xl border p-3 text-left transition-colors focus-visible:ring-3 focus-visible:ring-ring/40 focus-visible:outline-none",
					active ? "border-primary bg-primary/[0.04] ring-3 ring-primary/15" : "border-border hover:border-foreground/20"
				)}
			>
				<div class="text-[13px] font-medium">{s.label}</div>
				<div class="text-[12px] text-muted-foreground">{s.hint}</div>
			</button>
		{/each}
	</div>
	<SettingsField label="Fail power actions" description="Tasks go Pending, Running, then Failed, to preview error feedback.">
		<Switch
			checked={mock.failOperations}
			onCheckedChange={(v) => mock.setFailOperations(v)}
			aria-label="Fail power actions"
		/>
	</SettingsField>
</SettingsSection>
