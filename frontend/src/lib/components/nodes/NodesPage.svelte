<script lang="ts">
	import PageTitle from "#lib/components/common/PageTitle.svelte";
	import { LayoutGrid, List, RefreshCw, Server } from "@lucide/svelte";
	import { Button } from "#lib/components/ui/button/index.js";
	import * as Card from "#lib/components/ui/card/index.js";
	import { Skeleton } from "#lib/components/ui/skeleton/index.js";
	import * as Tabs from "#lib/components/ui/tabs/index.js";
	import EmptyState from "#lib/components/common/EmptyState.svelte";
	import ErrorState from "#lib/components/common/ErrorState.svelte";
	import PageHeader from "#lib/components/common/PageHeader.svelte";
	import NodesTable from "#lib/components/infra/NodesTable.svelte";
	import { createNodesQuery } from "#lib/queries/index.js";
	import NodeCard from "./NodeCard.svelte";

	const q = createNodesQuery();
	let view = $state<"grid" | "table">("grid");
	const nodes = $derived(q.data ?? []);
	const online = $derived(nodes.filter((n) => n.status === "online").length);
</script>

<PageTitle title="Nodes" />

<div class="flex flex-col gap-6">
	<PageHeader
		title="Nodes"
		description={q.data ? `${nodes.length} Proxmox nodes · ${online} online` : "Physical hosts in your Proxmox cluster."}
	>
		{#snippet actions()}
			<Tabs.Root bind:value={view}>
				<Tabs.List aria-label="View">
					<Tabs.Trigger value="grid" aria-label="Grid view"><LayoutGrid aria-hidden="true" /></Tabs.Trigger>
					<Tabs.Trigger value="table" aria-label="Table view"><List aria-hidden="true" /></Tabs.Trigger>
				</Tabs.List>
			</Tabs.Root>
			<Button onclick={() => q.refetch()} disabled={q.isFetching}>
				<RefreshCw class={q.isFetching ? "animate-spin" : ""} aria-hidden="true" /> Refresh
			</Button>
		{/snippet}
	</PageHeader>

	{#if q.isLoading}
		<div class="grid gap-4 md:grid-cols-2 2xl:grid-cols-4" aria-busy="true" aria-label="Loading nodes">
			{#each { length: 4 }, i (i)}
				<Card.Root class="space-y-4 p-5">
					<Skeleton class="h-5 w-28" />
					<Skeleton class="h-2 w-full" />
					<Skeleton class="h-2 w-full" />
					<Skeleton class="h-10 w-full" />
				</Card.Root>
			{/each}
		</div>
	{:else if q.error && !q.data}
		<Card.Root><ErrorState error={q.error} onRetry={() => q.refetch()} /></Card.Root>
	{:else if nodes.length === 0}
		<Card.Root>
			<EmptyState icon={Server} title="No nodes found" description="Connect a Proxmox cluster in Settings to see its nodes." />
		</Card.Root>
	{:else if view === "grid"}
		<div class="grid gap-4 md:grid-cols-2 2xl:grid-cols-4">
			{#each nodes as n (n.name)}<NodeCard node={n} />{/each}
		</div>
	{:else}
		<Card.Root class="overflow-hidden"><NodesTable {nodes} /></Card.Root>
	{/if}
</div>
