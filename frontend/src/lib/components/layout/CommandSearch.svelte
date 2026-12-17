<script lang="ts">
	import { goto } from "$app/navigation";
	import { CornerDownLeft, Database, Server } from "@lucide/svelte";
	import type { LucideIcon } from "@lucide/svelte";
	import * as Command from "#lib/components/ui/command/index.js";
	import InstanceIcon from "#lib/components/common/InstanceIcon.svelte";
	import type { InstanceType } from "#lib/api/types.js";
	import { NAV } from "#lib/nav.js";
	import { createInstancesQuery, createNodesQuery, createStorageQuery } from "#lib/queries/index.js";

	let { open = $bindable(false) }: { open: boolean } = $props();

	interface Result {
		id: string;
		group: string;
		label: string;
		hint?: string;
		to: string;
		icon?: LucideIcon;
		instanceType?: InstanceType;
	}

	let q = $state("");

	const instances = createInstancesQuery();
	const nodes = createNodesQuery();
	const storage = createStorageQuery();

	const results = $derived.by<Result[]>(() => {
		const s = q.trim().toLowerCase();
		const pages: Result[] = NAV.flatMap((g) =>
			g.items.map((i) => ({ id: `page-${i.to}`, group: "Pages", label: i.label, to: i.to, icon: i.icon }))
		);
		const inst: Result[] = (instances.data ?? []).map((i) => ({
			id: `inst-${i.type}-${i.vmid}`,
			group: i.type === "qemu" ? "Virtual machines" : "Containers",
			label: i.name,
			hint: `${i.vmid} · ${i.node} · ${i.status}`,
			to: `/${i.type === "qemu" ? "vms" : "containers"}/${i.vmid}`,
			instanceType: i.type,
		}));
		const nd: Result[] = (nodes.data ?? []).map((n) => ({
			id: `node-${n.name}`,
			group: "Nodes",
			label: n.name,
			hint: `${n.ip} · ${n.status}`,
			to: `/nodes/${n.name}`,
			icon: Server,
		}));
		const st: Result[] = (storage.data ?? []).map((p) => ({
			id: `st-${p.node}-${p.id}`,
			group: "Storage",
			label: p.id,
			hint: `${p.shared ? "shared" : p.node} · ${p.type}`,
			to: "/storage",
			icon: Database,
		}));
		if (!s) return [...pages.slice(0, 5), ...inst.slice(0, 4)];
		return [...pages, ...inst, ...nd, ...st]
			.filter((r) => `${r.label} ${r.hint ?? ""}`.toLowerCase().includes(s))
			.slice(0, 30);
	});

	// Results arrive pre-sorted by group; keep that order when grouping.
	const groups = $derived.by(() => {
		const out: Array<{ name: string; items: Result[] }> = [];
		for (const r of results) {
			const last = out.at(-1);
			if (last && last.name === r.group) last.items.push(r);
			else out.push({ name: r.group, items: [r] });
		}
		return out;
	});

	$effect(() => {
		if (open) q = "";
	});

	function go(r: Result) {
		open = false;
		goto(r.to);
	}
</script>

<Command.Dialog
	bind:open
	shouldFilter={false}
	title="Search"
	description="Search VMs, containers, nodes and storage"
	class="top-[12vh] max-w-[calc(100vw-32px)] rounded-[16px]! sm:max-w-xl"
>
	<Command.Input bind:value={q} placeholder="Search VMs, containers, nodes, storage…" />
	<Command.List class="max-h-[min(420px,60vh)] p-1">
		{#if results.length === 0}
			<p class="py-10 text-center text-[13px] text-muted-foreground">No results for “{q}”.</p>
		{/if}
		{#each groups as g (g.name)}
			<Command.Group heading={g.name}>
				{#each g.items as r (r.id)}
					<Command.Item value={r.id} onSelect={() => go(r)} class="group/result cursor-pointer gap-3 py-2 text-[13px]">
						{#if r.instanceType}
							<InstanceIcon type={r.instanceType} class="size-6 rounded-md [&_svg]:size-3.5" />
						{:else if r.icon}
							<r.icon class="size-4 text-muted-foreground" />
						{/if}
						<span class="flex-1 truncate font-medium">{r.label}</span>
						{#if r.hint}<span class="truncate text-[12px] text-muted-foreground">{r.hint}</span>{/if}
						<CornerDownLeft class="hidden size-3.5 text-muted-foreground group-data-selected/result:block" />
					</Command.Item>
				{/each}
			</Command.Group>
		{/each}
	</Command.List>
</Command.Dialog>
