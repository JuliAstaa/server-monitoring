<script lang="ts">
	import type { AppSettings } from "#lib/api/types.js";
	import { Input } from "#lib/components/ui/input/index.js";
	import FilterSelect from "#lib/components/common/FilterSelect.svelte";
	import SettingsField from "./SettingsField.svelte";
	import SettingsSection from "./SettingsSection.svelte";

	let { d = $bindable() }: { d: AppSettings["general"] } = $props();

	const TIMEZONES = ["UTC", "Asia/Makassar", "Asia/Jakarta", "Asia/Singapore", "Europe/Berlin", "America/New_York"];
	// Keep a stored timezone selectable even when it's not in the short list.
	const tzOptions = $derived(
		[...new Set([...TIMEZONES, d.timezone])].map((t) => ({ value: t, label: t }))
	);
</script>

<SettingsSection title="General settings" description="Basic preferences for this dashboard.">
	<SettingsField label="Display name" description="Shown in the sidebar and browser title." for="displayName">
		<Input id="displayName" bind:value={d.displayName} />
	</SettingsField>
	<SettingsField label="Default landing page" description="The first page after signing in.">
		<FilterSelect
			value={d.landingPage}
			label="Default landing page"
			class="w-full"
			options={[
				{ value: "overview", label: "Overview" },
				{ value: "monitoring", label: "Monitoring" },
				{ value: "vms", label: "Virtual Machines" },
			]}
			onChange={(v) => (d.landingPage = v as AppSettings["general"]["landingPage"])}
		/>
	</SettingsField>
	<SettingsField label="Auto-refresh interval" description="How often live status is polled from the backend.">
		<FilterSelect
			value={String(d.refreshIntervalSec)}
			label="Auto-refresh interval"
			class="w-full"
			options={[
				...[5, 15, 30, 60].map((s) => ({ value: String(s), label: `Every ${s} seconds` })),
				{ value: "0", label: "Off (manual refresh)" },
			]}
			onChange={(v) => (d.refreshIntervalSec = Number(v))}
		/>
	</SettingsField>
	<SettingsField label="Timezone">
		<FilterSelect value={d.timezone} label="Timezone" class="w-full" options={tzOptions} onChange={(v) => (d.timezone = v)} />
	</SettingsField>
	<SettingsField label="Timestamps" description="Relative (5m ago) or absolute (Dec 11, 13:37).">
		<FilterSelect
			value={d.dateFormat}
			label="Timestamps"
			class="w-full"
			options={[
				{ value: "relative", label: "Relative" },
				{ value: "absolute", label: "Absolute" },
			]}
			onChange={(v) => (d.dateFormat = v as "relative" | "absolute")}
		/>
	</SettingsField>
</SettingsSection>
