<script lang="ts" generics="K extends string">
	import { ArrowDown, ArrowUp, ArrowUpDown } from "@lucide/svelte";
	import * as Table from "#lib/components/ui/table/index.js";
	import { cn } from "#lib/utils.js";

	/** Sortable column header with `aria-sort`. Clicking the active column flips direction. */
	interface Props {
		key: K;
		label: string;
		sort: { key: K; dir: "asc" | "desc" };
		onSort: (key: K) => void;
		class?: string;
	}
	let { key, label, sort, onSort, class: className }: Props = $props();

	const active = $derived(sort.key === key);
	const Icon = $derived(!active ? ArrowUpDown : sort.dir === "asc" ? ArrowUp : ArrowDown);
</script>

<Table.Head
	class={className}
	aria-sort={active ? (sort.dir === "asc" ? "ascending" : "descending") : "none"}
>
	<button
		type="button"
		class={cn(
			"inline-flex cursor-pointer items-center gap-1 rounded hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring/40 focus-visible:outline-none",
			active && "text-foreground"
		)}
		onclick={() => onSort(key)}
	>
		{label}
		<Icon class={cn("size-3", !active && "opacity-40")} aria-hidden="true" />
	</button>
</Table.Head>
