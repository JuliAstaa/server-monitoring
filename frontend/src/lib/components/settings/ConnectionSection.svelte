<script lang="ts">
	import { createMutation } from "@tanstack/svelte-query";
	import { CircleCheck, CircleX, KeyRound, LoaderCircle, PlugZap } from "@lucide/svelte";
	import { api } from "#lib/api/client.js";
	import type { AppSettings, ConnectionTestResult } from "#lib/api/types.js";
	import { Button } from "#lib/components/ui/button/index.js";
	import { Input } from "#lib/components/ui/input/index.js";
	import { Switch } from "#lib/components/ui/switch/index.js";
	import { errorCopy } from "#lib/components/common/error-copy.js";
	import { cn } from "#lib/utils.js";
	import NumberField from "./NumberField.svelte";
	import SettingsField from "./SettingsField.svelte";
	import SettingsSection from "./SettingsSection.svelte";
	import type { SettingsErrors } from "./validate.js";

	/**
	 * The token secret is write-only: the stored value is never in `d` and never shown.
	 * `secret` is null until the user chooses Replace; a new value only lives in this form until saved.
	 */
	interface Props {
		d: AppSettings["connection"];
		secret: string | null;
		dirty: boolean;
		errors: SettingsErrors;
	}
	let { d = $bindable(), secret = $bindable(), dirty, errors }: Props = $props();

	let result = $state<ConnectionTestResult | null>(null);
	const test = createMutation(() => ({
		mutationFn: () => api.testConnection(),
		onSuccess: (r: ConnectionTestResult) => (result = r),
		onError: (e: unknown) => (result = { ok: false, message: errorCopy(e).message }),
	}));
</script>

<SettingsSection
	title="Proxmox connection"
	description="API token used by the backend to talk to Proxmox VE. Credentials are stored server-side only."
>
	<SettingsField label="API endpoint" description="Any node in the cluster, including port 8006." for="apiUrl">
		<Input id="apiUrl" class="font-mono text-[12px]" bind:value={d.apiUrl} spellcheck={false} />
	</SettingsField>
	<SettingsField label="API token ID" description="Format user@realm!tokenname." for="tokenId">
		<Input id="tokenId" class="font-mono text-[12px]" bind:value={d.tokenId} autocomplete="off" spellcheck={false} />
	</SettingsField>
	<SettingsField label="API token secret" description="Write-only. The stored secret is never sent back to the browser.">
		{#if secret === null}
			<div class="flex w-full items-center gap-2">
				<div class="flex h-9 flex-1 items-center gap-2 rounded-input border border-border bg-surface-muted px-3 text-[13px]">
					<KeyRound class="size-4 text-muted-foreground" aria-hidden="true" />
					{#if d.hasTokenSecret}
						<span class="tracking-[0.2em] text-muted-foreground" aria-label="Secret stored, hidden">••••••••••••</span>
					{:else}
						<span class="text-muted-foreground">Not set</span>
					{/if}
				</div>
				<Button variant="secondary" onclick={() => (secret = "")}>{d.hasTokenSecret ? "Replace" : "Set secret"}</Button>
			</div>
		{:else}
			<div class="flex w-full items-center gap-2">
				<!-- svelte-ignore a11y_autofocus -->
				<Input
					type="password"
					autofocus
					autocomplete="new-password"
					placeholder="Paste new token secret"
					bind:value={secret}
					aria-label="New API token secret"
					spellcheck={false}
				/>
				<Button variant="ghost" onclick={() => (secret = null)}>Cancel</Button>
			</div>
		{/if}
	</SettingsField>
	<SettingsField
		label="Verify TLS certificate"
		description="Turn off only for self-signed certificates on a trusted network."
	>
		<div class="flex items-center gap-3">
			{#if !d.verifyTls}<span class="text-[12px] text-warning">Verification off</span>{/if}
			<Switch bind:checked={d.verifyTls} aria-label="Verify TLS certificate" />
		</div>
	</SettingsField>
	<SettingsField label="Request timeout" for="timeout" error={errors.timeoutSec}>
		<NumberField id="timeout" bind:value={d.timeoutSec} suffix="sec" min={1} max={60} invalid={!!errors.timeoutSec} />
	</SettingsField>
	<SettingsField
		label="Test connection"
		description={dirty ? "Uses the saved settings. Save your changes first to test them." : "Uses the saved settings."}
	>
		<div class="flex w-full flex-col items-stretch gap-2 md:items-end">
			<Button variant="secondary" onclick={() => test.mutate()} disabled={test.isPending} class="md:self-end">
				{#if test.isPending}<LoaderCircle class="animate-spin" aria-hidden="true" />{:else}<PlugZap aria-hidden="true" />{/if}
				{test.isPending ? "Testing…" : "Test connection"}
			</Button>
			{#if result && !test.isPending}
				<p role="status" class={cn("flex items-start gap-1.5 text-[12px]", result.ok ? "text-success" : "text-danger")}>
					{#if result.ok}
						<CircleCheck class="mt-px size-3.5 shrink-0" aria-hidden="true" />
					{:else}
						<CircleX class="mt-px size-3.5 shrink-0" aria-hidden="true" />
					{/if}
					<span>
						{result.message}{#if result.latencyMs !== undefined}{` (${result.latencyMs} ms)`}{/if}
					</span>
				</p>
			{/if}
		</div>
	</SettingsField>
</SettingsSection>
