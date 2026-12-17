<script lang="ts">
	import PageTitle from "#lib/components/common/PageTitle.svelte";
	import { untrack } from "svelte";
	import { Clock, Cpu, HardDrive, MemoryStick, Network, SearchX } from "@lucide/svelte";
	import type { InstanceType } from "#lib/api/types.js";
	import { Button } from "#lib/components/ui/button/index.js";
	import * as Card from "#lib/components/ui/card/index.js";
	import BackLink from "#lib/components/common/BackLink.svelte";
	import Callout from "#lib/components/common/Callout.svelte";
	import DetailSkeleton from "#lib/components/common/DetailSkeleton.svelte";
	import EmptyState from "#lib/components/common/EmptyState.svelte";
	import ErrorState from "#lib/components/common/ErrorState.svelte";
	import { isApiError } from "#lib/components/common/error-copy.js";
	import MiniCard from "#lib/components/common/MiniCard.svelte";
	import SectionTitle from "#lib/components/common/SectionTitle.svelte";
	import ActivityList from "#lib/components/infra/ActivityList.svelte";
	import { formatBytes, formatPct, formatRate, formatUptime, ratio } from "#lib/format.js";
	import { createActivityQuery, createInstanceQuery } from "#lib/queries/index.js";
	import InstanceConfigCards from "./InstanceConfigCards.svelte";
	import InstanceDevicesCards from "./InstanceDevicesCards.svelte";
	import InstanceHeader from "./InstanceHeader.svelte";
	import InstancePerformance from "./InstancePerformance.svelte";

	/** Detail page for /vms/[vmid] and /containers/[vmid]. */
	let { type, vmid }: { type: InstanceType; vmid: number } = $props();

	// The parent remounts this component (via {#key}) when the target changes, so the query
	// identity is captured once. Reading props inside the getters would race route teardown.
	const id = untrack(() => ({ type, vmid }));
	const q = createInstanceQuery(
		() => id.type,
		() => id.vmid
	);
	const activity = createActivityQuery(() => ({ resourceId: String(id.vmid), limit: 8 }));

	const listHref = $derived(type === "qemu" ? "/vms" : "/containers");
	const listLabel = $derived(type === "qemu" ? "Virtual Machines" : "LXC Containers");
	const inst = $derived(q.data);
	const on = $derived(inst?.status === "running");
	const memR = $derived(inst ? ratio(inst.memory.used, inst.memory.total) : 0);
	const diskR = $derived(inst ? ratio(inst.disk.used, inst.disk.total) : 0);
	const since = $derived(
		inst && on
			? new Date(Date.now() - inst.uptime * 1000).toLocaleDateString(undefined, { month: "short", day: "numeric" })
			: ""
	);
</script>

<PageTitle title={inst?.name ?? `${type === "qemu" ? "VM" : "CT"} ${Number.isInteger(vmid) ? vmid : ""}`.trim()} />

<div class="flex flex-col gap-6">
	<BackLink href={listHref} label={listLabel} />

	{#if q.isLoading}
		<DetailSkeleton label="Loading instance" />
	{:else if !inst}
		<Card.Root>
			{#if isApiError(q.error, "not_found")}
				<EmptyState
					icon={SearchX}
					title={Number.isInteger(vmid)
						? `${type === "qemu" ? "VM" : "Container"} ${vmid} not found`
						: `${type === "qemu" ? "VM" : "Container"} not found`}
					description={Number.isInteger(vmid)
						? "It may have been deleted, migrated, or the ID is wrong."
						: "The address doesn't contain a valid numeric ID."}
				>
					{#snippet action()}<Button size="sm" href={listHref}>Back to {listLabel}</Button>{/snippet}
				</EmptyState>
			{:else}
				<ErrorState error={q.error} onRetry={() => q.refetch()} />
			{/if}
		</Card.Root>
	{:else}
		<InstanceHeader {inst} />

		{#if inst.status === "unknown"}
			<Callout tone="warning" title={`Node ${inst.node} is offline`}>
				Status and live metrics are unknown until the node reconnects. Management actions are disabled.
			</Callout>
		{/if}

		<section aria-label="Overview" class="grid grid-cols-2 gap-4 md:grid-cols-3 xl:grid-cols-5">
			<MiniCard
				icon={Cpu}
				label="CPU"
				value={on ? formatPct(inst.cpu.usage) : "–"}
				sub={`${inst.cpu.cores} vCPU allocated`}
				bar={on ? inst.cpu.usage : undefined}
			/>
			<MiniCard
				icon={MemoryStick}
				label="Memory"
				value={on ? formatPct(memR) : "–"}
				sub={on
					? `${formatBytes(inst.memory.used)} of ${formatBytes(inst.memory.total)}`
					: `${formatBytes(inst.memory.total)} allocated`}
				bar={on ? memR : undefined}
			/>
			<MiniCard
				icon={HardDrive}
				label={inst.type === "lxc" ? "Root filesystem" : "Disk"}
				value={formatPct(diskR)}
				sub={`${formatBytes(inst.disk.used)} of ${formatBytes(inst.disk.total)}`}
				bar={diskR}
			/>
			<MiniCard
				icon={Network}
				label="Network"
				value={on ? formatRate(inst.netIn + inst.netOut) : "–"}
				sub={on ? `↓ ${formatRate(inst.netIn)}  ↑ ${formatRate(inst.netOut)}` : "No traffic"}
			/>
			<MiniCard
				icon={Clock}
				label="Uptime"
				value={on ? formatUptime(inst.uptime) : "–"}
				sub={on ? `since ${since}` : "Not running"}
			/>
		</section>

		{#key `${inst.type}-${inst.vmid}`}
			<InstancePerformance {inst} />
		{/key}

		<section aria-label="Configuration" class="grid gap-4 xl:grid-cols-2">
			<InstanceConfigCards {inst} />
			<InstanceDevicesCards {inst} />
		</section>

		<section aria-label="Recent activity">
			<SectionTitle>Recent activity</SectionTitle>
			<Card.Root>
				<Card.Content class="pt-5">
					{#if activity.error && !activity.data}
						<ErrorState error={activity.error} onRetry={() => activity.refetch()} compact />
					{:else}
						<ActivityList
							events={activity.data}
							loading={activity.isLoading}
							emptyText={`No activity recorded for ${inst.name}`}
						/>
					{/if}
				</Card.Content>
			</Card.Root>
		</section>
	{/if}
</div>
