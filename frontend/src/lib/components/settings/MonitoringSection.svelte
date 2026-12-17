<script lang="ts">
	import type { AppSettings } from "#lib/api/types.js";
	import { Input } from "#lib/components/ui/input/index.js";
	import NumberField from "./NumberField.svelte";
	import SettingsField from "./SettingsField.svelte";
	import SettingsSection from "./SettingsSection.svelte";
	import type { SettingsErrors } from "./validate.js";

	let { d = $bindable(), errors }: { d: AppSettings["monitoring"]; errors: SettingsErrors } = $props();
</script>

<SettingsSection
	title="Monitoring configuration"
	description="Where historical metrics come from and when resources count as unhealthy."
>
	<SettingsField label="Prometheus URL" for="prom">
		<Input id="prom" class="font-mono text-[12px]" bind:value={d.prometheusUrl} spellcheck={false} />
	</SettingsField>
	<SettingsField label="Scrape interval" for="scrape" error={errors.scrapeIntervalSec}>
		<NumberField id="scrape" bind:value={d.scrapeIntervalSec} suffix="sec" min={1} invalid={!!errors.scrapeIntervalSec} />
	</SettingsField>
	<SettingsField label="Node Exporter port" for="nep" error={errors.nodeExporterPort}>
		<NumberField id="nep" bind:value={d.nodeExporterPort} min={1} max={65535} invalid={!!errors.nodeExporterPort} />
	</SettingsField>
	<SettingsField label="Metrics retention" for="ret" error={errors.retentionDays}>
		<NumberField id="ret" bind:value={d.retentionDays} suffix="days" min={1} invalid={!!errors.retentionDays} />
	</SettingsField>
	<SettingsField label="CPU warning threshold" description="Nodes above this are flagged." for="cpuw" error={errors.cpuWarnPct}>
		<NumberField id="cpuw" bind:value={d.cpuWarnPct} suffix="%" min={1} max={100} invalid={!!errors.cpuWarnPct} />
	</SettingsField>
	<SettingsField label="Memory warning threshold" for="memw" error={errors.memoryWarnPct}>
		<NumberField id="memw" bind:value={d.memoryWarnPct} suffix="%" min={1} max={100} invalid={!!errors.memoryWarnPct} />
	</SettingsField>
	<SettingsField label="Storage warning threshold" for="stw" error={errors.storageWarnPct}>
		<NumberField id="stw" bind:value={d.storageWarnPct} suffix="%" min={1} max={100} invalid={!!errors.storageWarnPct} />
	</SettingsField>
	<SettingsField
		label="Storage critical threshold"
		description="Must be higher than the warning threshold."
		for="stc"
		error={errors.storageCriticalPct}
	>
		<NumberField id="stc" bind:value={d.storageCriticalPct} suffix="%" min={1} max={100} invalid={!!errors.storageCriticalPct} />
	</SettingsField>
</SettingsSection>
