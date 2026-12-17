<script lang="ts">
	import { Network } from "@lucide/svelte";
	import type { NetworkInterface } from "#lib/api/types.js";
	import { Badge } from "#lib/components/ui/badge/index.js";
	import * as Card from "#lib/components/ui/card/index.js";
	import { Skeleton } from "#lib/components/ui/skeleton/index.js";
	import { formatRate } from "#lib/format.js";

	/** Bridges grouped by name: one Linux bridge usually exists on every node. */
	let { bridges, loading }: { bridges: NetworkInterface[]; loading: boolean } = $props();

	const groups = $derived.by(() => {
		const m = new Map<string, NetworkInterface[]>();
		for (const b of bridges) m.set(b.name, [...(m.get(b.name) ?? []), b]);
		return [...m.entries()].map(([name, members]) => {
			const live = members.filter((x) => x.status === "up");
			return {
				name,
				first: members[0],
				total: members.length,
				up: live.length,
				rx: live.reduce((a, x) => a + x.rxRate, 0),
				tx: live.reduce((a, x) => a + x.txRate, 0),
			};
		});
	});
</script>

<Card.Root class="min-w-0">
	<Card.Header><Card.Title>Bridges</Card.Title></Card.Header>
	<Card.Content class="flex flex-col gap-3">
		{#if loading}
			{#each { length: 2 }, i (i)}<Skeleton class="h-24 w-full" />{/each}
		{:else if groups.length === 0}
			<p class="text-[13px] text-muted-foreground">No Linux bridges configured.</p>
		{:else}
			{#each groups as g (g.name)}
				<div class="rounded-xl border border-border p-3.5">
					<div class="flex items-center justify-between gap-2">
						<div class="flex min-w-0 items-center gap-2">
							<Network class="size-4 shrink-0 text-muted-foreground" aria-hidden="true" />
							<span class="font-medium">{g.name}</span>
							{#if g.first.vlanAware}<Badge variant="outline">VLAN aware</Badge>{/if}
						</div>
						<span class="tabular shrink-0 text-[12px] text-muted-foreground">MTU {g.first.mtu}</span>
					</div>
					<p class="mt-1 truncate text-[12px] text-muted-foreground">
						{[g.first.comment, g.first.ports?.length ? `ports ${g.first.ports.join(", ")}` : null]
							.filter(Boolean)
							.join(" · ") || "–"}
					</p>
					<div class="mt-3 flex flex-wrap items-center justify-between gap-x-3 text-[12px]">
						<span class="text-foreground/75">{g.up} of {g.total} nodes up</span>
						<span class="tabular">
							<span class="text-muted-foreground" aria-label="Incoming">↓</span>
							{formatRate(g.rx)}
							<span class="ml-1.5 text-muted-foreground" aria-label="Outgoing">↑</span>
							{formatRate(g.tx)}
						</span>
					</div>
				</div>
			{/each}
		{/if}
	</Card.Content>
</Card.Root>
