<script lang="ts">
	import type { AppSettings } from "#lib/api/types.js";
	import { Input } from "#lib/components/ui/input/index.js";
	import { Switch } from "#lib/components/ui/switch/index.js";
	import SettingsField from "./SettingsField.svelte";
	import SettingsSection from "./SettingsSection.svelte";
	import type { SettingsErrors } from "./validate.js";

	let { d = $bindable(), errors }: { d: AppSettings["notifications"]; errors: SettingsErrors } = $props();

	const EVENTS: { key: keyof AppSettings["notifications"]["events"]; label: string; description: string }[] = [
		{ key: "nodeOffline", label: "Node goes offline", description: "A cluster node stops responding." },
		{ key: "connectionLost", label: "Proxmox connection lost", description: "The backend can't reach the Proxmox API." },
		{ key: "storageWarning", label: "Storage threshold reached", description: "A pool crosses the warning or critical threshold." },
		{ key: "operationFailed", label: "Management operation failed", description: "A start, shutdown, reboot or stop task fails." },
		{ key: "instanceStateChange", label: "Instance state changes", description: "Any VM or container starts or stops. Can be noisy." },
	];
</script>

<SettingsSection title="Notification preferences" description="Choose how and when the team is alerted.">
	<SettingsField label="Email" description="Sends to every administrator's address.">
		<Switch bind:checked={d.email} aria-label="Email notifications" />
	</SettingsField>
	<SettingsField label="Webhook" description="POST a JSON payload, for Slack, Discord or ntfy." error={errors.webhookUrl}>
		<div class="flex w-full items-center justify-end gap-3">
			{#if d.webhook}
				<Input
					placeholder="https://hooks.example.com/…"
					bind:value={d.webhookUrl}
					class="font-mono text-[12px]"
					aria-label="Webhook URL"
					aria-invalid={!!errors.webhookUrl || undefined}
					type="url"
					spellcheck={false}
				/>
			{/if}
			<Switch bind:checked={d.webhook} aria-label="Webhook notifications" />
		</div>
	</SettingsField>
	{#each EVENTS as e (e.key)}
		<SettingsField label={e.label} description={e.description}>
			<Switch bind:checked={d.events[e.key]} aria-label={e.label} />
		</SettingsField>
	{/each}
</SettingsSection>
