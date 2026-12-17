<script lang="ts">
	import PageTitle from "#lib/components/common/PageTitle.svelte";
	import { untrack } from "svelte";
	import { Clock, Cpu, Gauge, HardDrive, MemoryStick, SearchX, Server } from "@lucide/svelte";
	import { Button } from "#lib/components/ui/button/index.js";
	import * as Card from "#lib/components/ui/card/index.js";
	import BackLink from "#lib/components/common/BackLink.svelte";
	import Callout from "#lib/components/common/Callout.svelte";
	import DetailSkeleton from "#lib/components/common/DetailSkeleton.svelte";
	import EmptyState from "#lib/components/common/EmptyState.svelte";
	import ErrorState from "#lib/components/common/ErrorState.svelte";
	import { isApiError } from "#lib/components/common/error-copy.js";
	import KeyValue from "#lib/components/common/KeyValue.svelte";
	import MiniCard from "#lib/components/common/MiniCard.svelte";
	import StatusLabel from "#lib/components/common/StatusLabel.svelte";
	import { nodeStatusSpec } from "#lib/components/common/status.js";
	import { formatBytes, formatPct, formatUptime, ratio } from "#lib/format.js";
	import { createNodeQuery } from "#lib/queries/index.js";
	import NodeGuestsCard from "./NodeGuestsCard.svelte";
	import NodePerformance from "./NodePerformance.svelte";
	import NodeStorageCard from "./NodeStorageCard.svelte";

	let { name }: { name: string } = $props();

	// The parent remounts this component (via {#key}) when the target changes, so the query
	// identity is captured once. Reading props inside the getters would race route teardown.
	const nodeName = untrack(() => name);
	const q = createNodeQuery(() => nodeName);
	const n = $derived(q.data);
	const on = $derived(n?.status === "online");
	const enc = $derived(encodeURIComponent(name));
</script>

<PageTitle title={name} />

{#snippet kernel()}<span class="font-mono text-[12px]">{n?.kernel}</span>{/snippet}

<div class="flex flex-col gap-6">
	<BackLink href="/nodes" label="Nodes" />

	{#if q.isLoading}
		<DetailSkeleton label="Loading node" />
	{:else if !n}
		<Card.Root>
			{#if isApiError(q.error, "not_found")}
				<EmptyState icon={SearchX} title={`Node ${name} not found`} description="It may have been removed from the cluster.">
					{#snippet action()}<Button size="sm" href="/nodes">Back to nodes</Button>{/snippet}
				</EmptyState>
			{:else}
				<ErrorState error={q.error} onRetry={() => q.refetch()} />
			{/if}
		</Card.Root>
	{:else}
		<div class="flex flex-col gap-4 sm:flex-row sm:items-start sm:justify-between">
			<div class="flex min-w-0 items-start gap-4">
				<span class="flex size-12 shrink-0 items-center justify-center rounded-xl bg-foreground/[0.05] text-foreground/60">
					<Server class="size-6" aria-hidden="true" />
				</span>
				<div class="min-w-0">
					<div class="flex flex-wrap items-center gap-2">
						<h1 class="text-page font-semibold tracking-[-0.01em]">{n.name}</h1>
						<StatusLabel spec={nodeStatusSpec(n.status)} />
					</div>
					<div class="mt-1 flex flex-wrap gap-x-3 gap-y-1 text-[13px] text-muted-foreground">
						<span class="font-mono text-[12px]">{n.ip}</span>
						<span aria-hidden="true">·</span>
						<span>Proxmox VE {n.pveVersion}</span>
						<span aria-hidden="true">·</span>
						<span>{n.cpuModel}</span>
					</div>
				</div>
			</div>
			<div class="flex flex-wrap gap-2">
				<Button variant="secondary" href={`/vms?node=${enc}`}>View VMs</Button>
				<Button variant="secondary" href={`/containers?node=${enc}`}>View containers</Button>
			</div>
		</div>

		{#if !on}
			<Callout tone="danger" title="This node is not responding">
				Guests on {n.name} report an unknown state. Check power, network and the corosync link, then the node will
				rejoin automatically.
			</Callout>
		{/if}

		<section class="grid grid-cols-2 gap-4 md:grid-cols-3 xl:grid-cols-5" aria-label="Node resources">
			<MiniCard
				icon={Cpu}
				label="CPU"
				value={on ? formatPct(n.cpu.usage) : "–"}
				sub={`${n.cpu.cores} cores`}
				bar={on ? n.cpu.usage : undefined}
			/>
			<MiniCard
				icon={MemoryStick}
				label="Memory"
				value={on ? formatPct(ratio(n.memory.used, n.memory.total)) : "–"}
				sub={on ? `${formatBytes(n.memory.used)} of ${formatBytes(n.memory.total)}` : `${formatBytes(n.memory.total)} total`}
				bar={on ? ratio(n.memory.used, n.memory.total) : undefined}
			/>
			<MiniCard
				icon={HardDrive}
				label="Root filesystem"
				value={formatPct(ratio(n.rootfs.used, n.rootfs.total))}
				sub={`${formatBytes(n.rootfs.used)} of ${formatBytes(n.rootfs.total)}`}
				bar={ratio(n.rootfs.used, n.rootfs.total)}
			/>
			<MiniCard
				icon={Gauge}
				label="Load average"
				value={on ? n.loadAvg[0].toFixed(2) : "–"}
				sub={on ? `5m ${n.loadAvg[1].toFixed(2)} · 15m ${n.loadAvg[2].toFixed(2)}` : "–"}
			/>
			<MiniCard
				icon={Clock}
				label="Uptime"
				value={on ? formatUptime(n.uptime) : "–"}
				sub={on ? `Kernel ${n.kernel}` : "Offline"}
			/>
		</section>

		<NodePerformance node={n.name} online={on} />

		<div class="grid gap-4 xl:grid-cols-3">
			<div class="min-w-0 xl:col-span-2"><NodeGuestsCard node={n.name} /></div>
			<div class="flex min-w-0 flex-col gap-4">
				<Card.Root>
					<Card.Header><Card.Title>Node information</Card.Title></Card.Header>
					<Card.Content>
						<KeyValue
							items={[
								["CPU model", n.cpuModel],
								["Cores", n.cpu.cores],
								["Kernel", kernel],
								["PVE version", n.pveVersion],
								["Swap", `${formatBytes(n.swap.used)} / ${formatBytes(n.swap.total)}`],
							]}
						/>
					</Card.Content>
				</Card.Root>
				<NodeStorageCard node={n.name} />
			</div>
		</div>
	{/if}
</div>
