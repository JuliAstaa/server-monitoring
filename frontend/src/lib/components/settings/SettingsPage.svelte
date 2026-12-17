<script lang="ts">
	import PageTitle from "#lib/components/common/PageTitle.svelte";
	import { goto } from "$app/navigation";
	import { page } from "$app/state";
	import * as Card from "#lib/components/ui/card/index.js";
	import { Skeleton } from "#lib/components/ui/skeleton/index.js";
	import ErrorState from "#lib/components/common/ErrorState.svelte";
	import PageHeader from "#lib/components/common/PageHeader.svelte";
	import { createSettingsQuery } from "#lib/queries/index.js";
	import { mock } from "#lib/state/mock-controls.svelte.js";
	import { cn } from "#lib/utils.js";
	import AppearanceSection from "./AppearanceSection.svelte";
	import PrototypeSection from "./PrototypeSection.svelte";
	import { FORM_SECTIONS, SECTIONS, type FormSection, type SectionId } from "./sections.js";
	import SettingsForm from "./SettingsForm.svelte";
	import UsersSection from "./UsersSection.svelte";

	const settings = createSettingsQuery();

	// The Prototype section exists only in mock mode.
	const nav = $derived(SECTIONS.filter((s) => s.id !== "prototype" || mock.enabled));
	const section = $derived.by<SectionId>(() => {
		const s = page.url.searchParams.get("section");
		return nav.find((n) => n.id === s)?.id ?? "general";
	});
	const isForm = $derived(FORM_SECTIONS.includes(section));

	function select(id: SectionId) {
		const url = new URL(page.url.href);
		url.searchParams.set("section", id);
		goto(url, { replace: true, reset: false });
	}
</script>

<PageTitle title="Settings" />

<div class="flex flex-col gap-6">
	<PageHeader title="Settings" description="Configure the connection, monitoring and how the dashboard behaves." />
	<div class="grid gap-6 lg:grid-cols-[220px_minmax(0,1fr)]">
		<nav
			aria-label="Settings sections"
			class="-mx-1 flex gap-1 overflow-x-auto px-1 pb-1 lg:sticky lg:top-20 lg:mx-0 lg:flex-col lg:self-start lg:overflow-visible lg:px-0"
		>
			{#each nav as s (s.id)}
				{@const active = section === s.id}
				<button
					type="button"
					onclick={() => select(s.id)}
					aria-current={active ? "page" : undefined}
					class={cn(
						"flex h-9 shrink-0 cursor-pointer items-center gap-2.5 rounded-lg px-3 text-left text-[13px] whitespace-nowrap focus-visible:ring-2 focus-visible:ring-ring/40 focus-visible:outline-none",
						active
							? "bg-surface font-medium text-foreground shadow-soft ring-1 ring-border"
							: "text-foreground/70 hover:bg-foreground/[0.04] hover:text-foreground"
					)}
				>
					<s.icon class={cn("size-4", active ? "text-primary" : "text-muted-foreground")} aria-hidden="true" />
					{s.label}
				</button>
			{/each}
		</nav>

		<div class="min-w-0">
			{#if section === "users"}
				<UsersSection />
			{:else if section === "appearance"}
				<AppearanceSection />
			{:else if section === "prototype"}
				<PrototypeSection />
			{/if}

			{#if settings.data}
				<!-- Stays mounted (hidden) on the other sections so unsaved edits survive switching. -->
				<div hidden={!isForm}>
					<SettingsForm initial={settings.data} section={isForm ? (section as FormSection) : "general"} />
				</div>
			{:else if isForm && settings.error}
				<Card.Root><ErrorState error={settings.error} onRetry={() => settings.refetch()} /></Card.Root>
			{:else if isForm}
				<Card.Root aria-busy="true" aria-label="Loading settings">
					<Card.Content class="space-y-6 pt-6">
						{#each { length: 5 }, i (i)}<Skeleton class="h-10 w-full" />{/each}
					</Card.Content>
				</Card.Root>
			{/if}
		</div>
	</div>
</div>
