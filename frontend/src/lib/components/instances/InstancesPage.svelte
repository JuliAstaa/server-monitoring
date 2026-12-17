<script lang="ts">
	import PageTitle from "#lib/components/common/PageTitle.svelte";
	import { goto } from "$app/navigation";
	import { page } from "$app/state";
	import { Box, CircleStop, Cpu, Monitor, PlayCircle, RefreshCw } from "@lucide/svelte";
	import type { InstanceType } from "#lib/api/types.js";
	import { Button } from "#lib/components/ui/button/index.js";
	import * as Card from "#lib/components/ui/card/index.js";
	import EmptyState from "#lib/components/common/EmptyState.svelte";
	import ErrorState from "#lib/components/common/ErrorState.svelte";
	import PageHeader from "#lib/components/common/PageHeader.svelte";
	import StatCard from "#lib/components/common/StatCard.svelte";
	import StatCardSkeleton from "#lib/components/common/StatCardSkeleton.svelte";
	import TableSkeleton from "#lib/components/common/TableSkeleton.svelte";
	import { formatBytes, formatPct } from "#lib/format.js";
	import { createInstancesQuery, createNodesQuery } from "#lib/queries/index.js";
	import InstanceGridCard from "./InstanceGridCard.svelte";
	import InstancesTable from "./InstancesTable.svelte";
	import InstancesToolbar from "./InstancesToolbar.svelte";
	import { matchesSearch, sortInstances, type SortKey, type SortState } from "./sort.js";

	/** Shared page for VMs and LXC containers; `type` switches copy, icon and the disk label. */
	let { type }: { type: InstanceType } = $props();

	const COPY = {
		qemu: {
			title: "Virtual Machines",
			description: "Manage and monitor all virtual machines across your Proxmox infrastructure.",
			plural: "VMs",
			longPlural: "virtual machines",
			empty: "No VMs found",
		},
		lxc: {
			title: "LXC Containers",
			description: "Manage and monitor all Linux containers across your Proxmox infrastructure.",
			plural: "containers",
			longPlural: "containers",
			empty: "No LXC containers found",
		},
	} as const;
	const c = $derived(COPY[type]);
	const TypeIcon = $derived(type === "qemu" ? Monitor : Box);

	const query = createInstancesQuery(() => ({ type }));
	const nodes = createNodesQuery();

	let search = $state("");
	let view = $state<"table" | "grid">("table");
	let sort = $state<SortState>({ key: "vmid", dir: "asc" });

	// Node and status live in the URL so links like /vms?node=pve-02 work.
	const node = $derived(page.url.searchParams.get("node") ?? "all");
	const status = $derived(page.url.searchParams.get("status") ?? "all");

	function setParam(key: string, value: string) {
		const url = new URL(page.url.href);
		if (value === "all") url.searchParams.delete(key);
		else url.searchParams.set(key, value);
		goto(url, { replace: true, reset: false });
	}

	function clearFilters() {
		search = "";
		const url = new URL(page.url.href);
		url.search = "";
		goto(url, { replace: true, reset: false });
	}

	function onSort(key: SortKey) {
		sort = { key, dir: sort.key === key && sort.dir === "asc" ? "desc" : "asc" };
	}

	const all = $derived(query.data ?? []);
	const rows = $derived.by(() => {
		const q = search.trim().toLowerCase();
		const filtered = all.filter(
			(i) =>
				(node === "all" || i.node === node) &&
				(status === "all" || i.status === status) &&
				matchesSearch(i, q)
		);
		return sortInstances(filtered, sort);
	});
	const filtersActive = $derived(node !== "all" || status !== "all" || search !== "");

	const stats = $derived.by(() => {
		const running = all.filter((i) => i.status === "running");
		return {
			nodes: new Set(all.map((i) => i.node)).size,
			running: running.length,
			stopped: all.filter((i) => i.status === "stopped").length,
			unknown: all.filter((i) => i.status === "unknown").length,
			cpuAvg: running.length ? running.reduce((a, i) => a + i.cpu.usage, 0) / running.length : 0,
			memUsed: running.reduce((a, i) => a + i.memory.used, 0),
			memAlloc: running.reduce((a, i) => a + i.memory.total, 0),
		};
	});
</script>

<PageTitle title={c.title} />

<div class="flex flex-col gap-6">
	<PageHeader title={c.title} description={c.description}>
		{#snippet actions()}
			<Button onclick={() => query.refetch()} disabled={query.isFetching}>
				<RefreshCw class={query.isFetching ? "animate-spin" : ""} aria-hidden="true" /> Refresh
			</Button>
		{/snippet}
	</PageHeader>

	<section aria-label="Summary" class="grid grid-cols-2 gap-4 xl:grid-cols-4">
		{#if query.isLoading || (query.error && !query.data)}
			{#each { length: 4 }, i (i)}<StatCardSkeleton />{/each}
		{:else}
			<StatCard
				icon={TypeIcon}
				label={`Total ${c.plural}`}
				value={all.length}
				sub={`across ${stats.nodes} node${stats.nodes === 1 ? "" : "s"}`}
			/>
			<StatCard
				icon={PlayCircle}
				label="Running"
				value={stats.running}
				accent="success"
				sub={all.length ? `${formatPct(stats.running / all.length)} of ${c.plural}` : "–"}
			/>
			<StatCard
				icon={CircleStop}
				label="Stopped"
				value={stats.stopped}
				sub={`${stats.unknown} unknown (node offline)`}
			/>
			<StatCard
				icon={Cpu}
				label="Resource utilization"
				sub={`${formatBytes(stats.memUsed)} of ${formatBytes(stats.memAlloc)} RAM in use`}
			>
				{#snippet value()}
					{formatPct(stats.cpuAvg)}<span class="ml-1 text-[13px] font-normal text-muted-foreground">avg CPU</span>
				{/snippet}
			</StatCard>
		{/if}
	</section>

	<Card.Root class="overflow-hidden">
		<InstancesToolbar
			plural={c.plural}
			bind:search
			bind:view
			{node}
			{status}
			nodes={nodes.data ?? []}
			count={query.data ? { shown: rows.length, total: all.length } : undefined}
			{filtersActive}
			onNode={(v) => setParam("node", v)}
			onStatus={(v) => setParam("status", v)}
			onClear={clearFilters}
		/>

		{#if query.isLoading}
			<TableSkeleton rows={7} cols={8} />
		{:else if query.error && !query.data}
			<ErrorState error={query.error} onRetry={() => query.refetch()} />
		{:else if all.length === 0}
			<EmptyState
				icon={TypeIcon}
				title={c.empty}
				description={`This cluster has no ${c.longPlural} yet. ${c.title} created in Proxmox will appear here automatically.`}
			/>
		{:else if rows.length === 0}
			<EmptyState
				title={`No ${c.plural} match these filters`}
				description="Try a different search term or clear the filters."
			>
				{#snippet action()}<Button size="sm" onclick={clearFilters}>Clear filters</Button>{/snippet}
			</EmptyState>
		{:else if view === "table"}
			<InstancesTable {type} {rows} {sort} {onSort} />
		{:else}
			<div class="grid gap-3 p-3 sm:grid-cols-2 xl:grid-cols-3 2xl:grid-cols-4">
				{#each rows as i (`${i.type}-${i.vmid}`)}<InstanceGridCard instance={i} />{/each}
			</div>
		{/if}
	</Card.Root>
</div>
