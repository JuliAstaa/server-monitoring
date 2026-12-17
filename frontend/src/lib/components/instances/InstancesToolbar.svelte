<script lang="ts">
	import { LayoutGrid, List, X } from "@lucide/svelte";
	import type { ProxmoxNode } from "#lib/api/types.js";
	import { Button } from "#lib/components/ui/button/index.js";
	import FilterSelect from "#lib/components/common/FilterSelect.svelte";
	import SearchInput from "#lib/components/common/SearchInput.svelte";
	import * as Tabs from "#lib/components/ui/tabs/index.js";

	interface Props {
		plural: string;
		search: string;
		node: string;
		status: string;
		view: "table" | "grid";
		nodes: ProxmoxNode[];
		/** "n of m" counter; hidden while loading. */
		count?: { shown: number; total: number };
		filtersActive: boolean;
		onNode: (v: string) => void;
		onStatus: (v: string) => void;
		onClear: () => void;
	}
	let {
		plural,
		search = $bindable(),
		node,
		status,
		view = $bindable(),
		nodes,
		count,
		filtersActive,
		onNode,
		onStatus,
		onClear,
	}: Props = $props();

	const STATUSES = [
		{ value: "all", label: "All statuses" },
		{ value: "running", label: "Running" },
		{ value: "stopped", label: "Stopped" },
		{ value: "unknown", label: "Unknown" },
	];
</script>

<div class="flex flex-wrap items-center gap-2 border-b border-border p-3">
	<SearchInput bind:value={search} placeholder={`Search ${plural} by name, ID, tag, IP`} label={`Search ${plural}`} />
	<FilterSelect
		value={node}
		label="Filter by node"
		onChange={onNode}
		options={[{ value: "all", label: "All nodes" }, ...nodes.map((n) => ({ value: n.name, label: n.name }))]}
	/>
	<FilterSelect value={status} label="Filter by status" onChange={onStatus} options={STATUSES} class="w-[140px]" />
	{#if filtersActive}
		<Button variant="ghost" size="sm" onclick={onClear}><X aria-hidden="true" /> Clear</Button>
	{/if}
	<div class="ml-auto flex items-center gap-3">
		{#if count}
			<span class="hidden text-[12px] text-muted-foreground sm:inline" aria-live="polite">
				{count.shown} of {count.total}
			</span>
		{/if}
		<Tabs.Root bind:value={view}>
			<Tabs.List aria-label="View">
				<Tabs.Trigger value="table" aria-label="Table view"><List aria-hidden="true" /></Tabs.Trigger>
				<Tabs.Trigger value="grid" aria-label="Grid view"><LayoutGrid aria-hidden="true" /></Tabs.Trigger>
			</Tabs.List>
		</Tabs.Root>
	</div>
</div>
