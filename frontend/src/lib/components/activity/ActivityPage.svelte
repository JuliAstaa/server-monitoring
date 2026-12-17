<script lang="ts">
	import PageTitle from "#lib/components/common/PageTitle.svelte";
	import { ChevronLeft, ChevronRight, RefreshCw, ScrollText, X } from "@lucide/svelte";
	import type { ActivityQuery, ActivityResult, ResourceType } from "#lib/api/types.js";
	import { Button } from "#lib/components/ui/button/index.js";
	import * as Card from "#lib/components/ui/card/index.js";
	import EmptyState from "#lib/components/common/EmptyState.svelte";
	import ErrorState from "#lib/components/common/ErrorState.svelte";
	import FilterSelect from "#lib/components/common/FilterSelect.svelte";
	import PageHeader from "#lib/components/common/PageHeader.svelte";
	import SearchInput from "#lib/components/common/SearchInput.svelte";
	import TableSkeleton from "#lib/components/common/TableSkeleton.svelte";
	import { createActivityQuery } from "#lib/queries/index.js";
	import { clock } from "#lib/state/clock.svelte.js";
	import { ACTION_LABELS, DATE_RANGES, RESOURCE_LABEL, type DateRange } from "./activity.js";
	import ActivityTable from "./ActivityTable.svelte";

	const PAGE_SIZE = 15;

	let search = $state("");
	let debounced = $state("");
	let range = $state<DateRange>("7d");
	let user = $state("all");
	let rtype = $state("all");
	let action = $state("all");
	let result = $state("all");
	let page = $state(0);

	// Debounce typing so the HTTP backend isn't queried on every keystroke.
	$effect(() => {
		const v = search.trim();
		const t = setTimeout(() => (debounced = v), 250);
		return () => clearTimeout(t);
	});

	// "since" moves with the clock but only changes once a minute, so the query key stays stable.
	const minute = $derived(Math.floor(clock.now / 60_000) * 60_000);
	const query = $derived<ActivityQuery>({
		search: debounced || undefined,
		since: (() => {
			const days = DATE_RANGES.find((r) => r.value === range)?.days ?? 0;
			return days ? new Date(minute - days * 86_400_000).toISOString() : undefined;
		})(),
		user: user === "all" ? undefined : user,
		resourceType: rtype === "all" ? undefined : (rtype as ResourceType),
		action: action === "all" ? undefined : action,
		result: result === "all" ? undefined : (result as ActivityResult),
	});

	const q = createActivityQuery(() => query);
	// Unfiltered list feeds the user and action options.
	const all = createActivityQuery(() => ({}));

	const events = $derived(q.data ?? []);
	const pages = $derived(Math.max(1, Math.ceil(events.length / PAGE_SIZE)));
	const current = $derived(Math.min(page, pages - 1));
	const visible = $derived(events.slice(current * PAGE_SIZE, (current + 1) * PAGE_SIZE));

	const userOptions = $derived([
		{ value: "all", label: "All users" },
		...[...new Set((all.data ?? []).map((e) => e.user))].sort().map((u) => ({ value: u, label: u })),
	]);
	const actionOptions = $derived([
		{ value: "all", label: "All actions" },
		...[...new Set((all.data ?? []).map((e) => e.action))].map((a) => ({ value: a, label: ACTION_LABELS[a] ?? a })),
	]);
	const resourceOptions = [
		{ value: "all", label: "All resources" },
		...(Object.keys(RESOURCE_LABEL) as ResourceType[]).map((r) => ({ value: r, label: RESOURCE_LABEL[r] })),
	];
	const resultOptions = [
		{ value: "all", label: "All results" },
		{ value: "success", label: "Success" },
		{ value: "failed", label: "Failed" },
		{ value: "warning", label: "Warning" },
		{ value: "info", label: "Info" },
	];
	const rangeOptions = DATE_RANGES.map((r) => ({ value: r.value, label: r.label }));

	const filtered = $derived(search !== "" || user !== "all" || rtype !== "all" || action !== "all" || result !== "all");

	/** Wraps a setter so any filter change jumps back to page 1. */
	const set = (fn: (v: string) => void) => (v: string) => {
		fn(v);
		page = 0;
	};
	function reset(everything = false) {
		search = "";
		debounced = "";
		user = rtype = action = result = "all";
		if (everything) range = "all";
		page = 0;
	}
</script>

<PageTitle title="Activity Logs" />

<div class="flex flex-col gap-6">
	<PageHeader title="Activity Logs" description="Every management operation, alert and connection event across the cluster.">
		{#snippet actions()}
			<Button onclick={() => q.refetch()} disabled={q.isFetching}>
				<RefreshCw class={q.isFetching ? "animate-spin" : ""} aria-hidden="true" /> Refresh
			</Button>
		{/snippet}
	</PageHeader>

	<Card.Root class="overflow-hidden">
		<div class="flex flex-wrap items-center gap-2 border-b border-border p-3">
			<SearchInput
				bind:value={search}
				placeholder="Search messages, resources, IDs"
				label="Search activity"
				oninput={() => (page = 0)}
				class="min-w-[220px] lg:max-w-xs"
			/>
			<FilterSelect value={range} label="Date range" options={rangeOptions} onChange={set((v) => (range = v as DateRange))} class="w-[140px]" />
			<FilterSelect value={user} label="User" options={userOptions} onChange={set((v) => (user = v))} class="w-[140px]" />
			<FilterSelect value={rtype} label="Resource type" options={resourceOptions} onChange={set((v) => (rtype = v))} />
			<FilterSelect value={action} label="Action" options={actionOptions} onChange={set((v) => (action = v))} />
			<FilterSelect value={result} label="Result" options={resultOptions} onChange={set((v) => (result = v))} class="w-[130px]" />
			{#if filtered}
				<Button variant="ghost" size="sm" onclick={() => reset()}><X aria-hidden="true" /> Clear</Button>
			{/if}
		</div>

		{#if q.isLoading}
			<TableSkeleton rows={10} cols={6} />
		{:else if q.error && !q.data}
			<ErrorState error={q.error} onRetry={() => q.refetch()} />
		{:else if events.length === 0}
			{#if filtered || range !== "all"}
				<EmptyState title="No events match these filters" description="Widen the date range or clear filters to see more.">
					{#snippet action()}<Button size="sm" onclick={() => reset(true)}>Show everything</Button>{/snippet}
				</EmptyState>
			{:else}
				<EmptyState
					icon={ScrollText}
					title="No activity logs"
					description="Management operations and infrastructure events will be recorded here."
				/>
			{/if}
		{:else}
			<ActivityTable events={visible} />
			<div class="flex flex-wrap items-center justify-between gap-2 border-t border-border px-4 py-3 text-[12px] text-muted-foreground">
				<span class="tabular" aria-live="polite">
					{current * PAGE_SIZE + 1}–{Math.min(events.length, (current + 1) * PAGE_SIZE)} of {events.length} events
				</span>
				<nav class="flex items-center gap-2" aria-label="Pagination">
					<Button variant="secondary" size="icon-sm" disabled={current === 0} onclick={() => (page = current - 1)} aria-label="Previous page">
						<ChevronLeft aria-hidden="true" />
					</Button>
					<span class="tabular">Page {current + 1} of {pages}</span>
					<Button variant="secondary" size="icon-sm" disabled={current >= pages - 1} onclick={() => (page = current + 1)} aria-label="Next page">
						<ChevronRight aria-hidden="true" />
					</Button>
				</nav>
			</div>
		{/if}
	</Card.Root>
</div>
