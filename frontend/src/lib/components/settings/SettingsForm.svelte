<script lang="ts">
	import { untrack } from "svelte";
	import { createMutation, useQueryClient } from "@tanstack/svelte-query";
	import { Check, CircleX, LoaderCircle } from "@lucide/svelte";
	import { api } from "#lib/api/client.js";
	import type { AppSettings, SettingsUpdate } from "#lib/api/types.js";
	import { Button } from "#lib/components/ui/button/index.js";
	import { errorCopy } from "#lib/components/common/error-copy.js";
	import { qk } from "#lib/queries/index.js";
	import ConnectionSection from "./ConnectionSection.svelte";
	import GeneralSection from "./GeneralSection.svelte";
	import MonitoringSection from "./MonitoringSection.svelte";
	import NotificationsSection from "./NotificationsSection.svelte";
	import type { FormSection } from "./sections.js";
	import { validateSettings } from "./validate.js";

	/**
	 * Editable settings. Mounted only once the settings have loaded; the draft is a local copy,
	 * so background refetches never overwrite what the user is typing.
	 */
	let { initial, section }: { initial: AppSettings; section: FormSection } = $props();

	const qc = useQueryClient();
	let baseline = $state(structuredClone(untrack(() => initial)));
	let draft = $state(structuredClone(untrack(() => initial)));
	let secret = $state<string | null>(null);
	let saved = $state(false);

	// JSON.stringify walks the proxies, so every field is tracked ($state.snapshot is not).
	const dirty = $derived(JSON.stringify(draft) !== JSON.stringify(baseline) || !!secret);
	const errors = $derived(validateSettings(draft));
	const invalid = $derived(Object.keys(errors).length > 0);

	const save = createMutation(() => ({
		mutationFn: () => {
			const snap = $state.snapshot(draft);
			// hasTokenSecret is read-only server state; the secret itself is sent only when replaced.
			const { hasTokenSecret: _ignored, ...connection } = snap.connection;
			void _ignored;
			const update: SettingsUpdate = { ...snap, connection };
			if (secret) update.tokenSecret = secret;
			return api.updateSettings(update);
		},
		onSuccess: (next: AppSettings) => {
			qc.setQueryData(qk.settings, next);
			baseline = structuredClone(next);
			draft = structuredClone(next);
			secret = null;
			saved = true;
		},
	}));

	function discard() {
		draft = structuredClone($state.snapshot(baseline));
		secret = null;
		save.reset();
	}

	// Any edit after a save hides the "Saved" confirmation.
	const status = $derived(
		save.error ? "error" : invalid && dirty ? "invalid" : dirty ? "dirty" : saved ? "saved" : "clean"
	);
</script>

<div class="flex flex-col gap-4">
	{#if section === "general"}
		<GeneralSection bind:d={draft.general} />
	{:else if section === "connection"}
		<ConnectionSection bind:d={draft.connection} bind:secret {dirty} {errors} />
	{:else if section === "monitoring"}
		<MonitoringSection bind:d={draft.monitoring} {errors} />
	{:else if section === "notifications"}
		<NotificationsSection bind:d={draft.notifications} {errors} />
	{/if}

	<div
		class="sticky bottom-4 z-20 flex flex-wrap items-center justify-end gap-3 rounded-xl border border-border bg-surface px-4 py-3 shadow-pop"
	>
		<span class="flex w-full min-w-0 items-center gap-1.5 text-[13px] sm:mr-auto sm:w-auto" aria-live="polite">
			{#if status === "error"}
				{@const c = errorCopy(save.error)}
				<span role="alert" class="flex items-start gap-1.5 text-danger">
					<CircleX class="mt-0.5 size-4 shrink-0" aria-hidden="true" />
					<span class="min-w-0 break-words">{c.title}: {c.message}</span>
				</span>
			{:else if status === "invalid"}
				<span class="text-danger">Fix the highlighted fields before saving.</span>
			{:else if status === "dirty"}
				<span class="text-muted-foreground">Unsaved changes</span>
			{:else if status === "saved"}
				<span class="flex items-center gap-1.5 text-success"><Check class="size-4" aria-hidden="true" /> Saved</span>
			{:else}
				<span class="text-muted-foreground">All changes saved</span>
			{/if}
		</span>
		<Button variant="ghost" disabled={!dirty || save.isPending} onclick={discard}>Discard</Button>
		<Button disabled={!dirty || invalid || save.isPending} onclick={() => save.mutate()}>
			{#if save.isPending}<LoaderCircle class="animate-spin" aria-hidden="true" />{/if}
			{save.isPending ? "Saving…" : "Save changes"}
		</Button>
	</div>
</div>
