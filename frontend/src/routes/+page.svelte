<script lang="ts">
	import PageTitle from "#lib/components/common/PageTitle.svelte";
	import { ArrowRight, Box, CircleStop, Monitor, PlayCircle, RefreshCw, Server } from "@lucide/svelte";
	import type { TimeRange } from "#lib/api/types.js";
	import { Button } from "#lib/components/ui/button/index.js";
	import * as Card from "#lib/components/ui/card/index.js";
	import ErrorState from "#lib/components/common/ErrorState.svelte";
	import PageHeader from "#lib/components/common/PageHeader.svelte";
	import SectionTitle from "#lib/components/common/SectionTitle.svelte";
	import StatCard from "#lib/components/common/StatCard.svelte";
	import StatCardSkeleton from "#lib/components/common/StatCardSkeleton.svelte";
	import TableSkeleton from "#lib/components/common/TableSkeleton.svelte";
	import TimeRangeTabs from "#lib/components/common/TimeRangeTabs.svelte";
	import ActivityList from "#lib/components/infra/ActivityList.svelte";
	import NodesTable from "#lib/components/infra/NodesTable.svelte";
	import HealthCard from "#lib/components/overview/HealthCard.svelte";
	import ResourceCard from "#lib/components/overview/ResourceCard.svelte";
	import StorageCard from "#lib/components/overview/StorageCard.svelte";
	import { formatBytes, formatPct, formatRate, formatRelative, ratio } from "#lib/format.js";
	import {
		createActivityQuery,
		createClusterMetricsQuery,
		createNodesQuery,
		createSummaryQuery,
	} from "#lib/queries/index.js";
	import { clock } from "#lib/state/clock.svelte.js";

	let range = $state<TimeRange>("24h");

	const summary = createSummaryQuery();
	const nodes = createNodesQuery();
	const metrics = createClusterMetricsQuery(() => range);
	const activity = createActivityQuery(() => ({ limit: 7 }));

	const s = $derived(summary.data);
	const pct = (v: number) => formatPct(v);

	function refreshAll() {
		summary.refetch();
		nodes.refetch();
		metrics.refetch();
		activity.refetch();
	}
</script>

<PageTitle title="Overview" />

<div class="flex flex-col gap-7">
	<PageHeader
		title="Overview"
		description={s
			? `${s.clusterName} cluster · ${s.nodes.total} nodes · ${s.vms.total + s.lxc.total} instances`
			: "Your Proxmox infrastructure at a glance"}
	>
		{#snippet actions()}
			{#if summary.dataUpdatedAt > 0}
				<span class="text-[12px] text-muted-foreground" aria-live="polite">
					Updated {formatRelative(new Date(summary.dataUpdatedAt).toISOString(), clock.now)}
				</span>
			{/if}
			<Button onclick={refreshAll} disabled={summary.isFetching}>
				<RefreshCw class={summary.isFetching ? "animate-spin" : ""} aria-hidden="true" /> Refresh
			</Button>
		{/snippet}
	</PageHeader>

	{#if summary.error && !s}
		<Card.Root>
			<ErrorState error={summary.error} onRetry={() => summary.refetch()} />
		</Card.Root>
	{:else}
		<section aria-label="Summary" class="grid grid-cols-2 gap-4 md:grid-cols-3 2xl:grid-cols-6">
			{#if !s}
				{#each { length: 6 }, i (i)}<StatCardSkeleton />{/each}
			{:else}
				{@const off = s.nodes.total - s.nodes.online}
				{@const unknown = s.vms.total + s.lxc.total - s.running - s.stopped}
				<StatCard icon={Server} label="Total nodes" value={s.nodes.total}>
					{#snippet sub()}
						<span>
							{s.nodes.online} online{#if off > 0}<span class="text-danger">{" · "}{off} offline</span>{/if}
						</span>
					{/snippet}
				</StatCard>
				<StatCard icon={Monitor} label="Virtual machines" value={s.vms.total} trend={s.trends.vms} />
				<StatCard icon={Box} label="LXC containers" value={s.lxc.total} trend={s.trends.lxc} />
				<StatCard
					icon={PlayCircle}
					label="Running instances"
					value={s.running}
					accent="success"
					trend={s.trends.running}
				/>
				<StatCard
					icon={CircleStop}
					label="Stopped instances"
					value={s.stopped}
					accent="neutral"
					sub={`${unknown} unknown`}
				/>
				<HealthCard health={s.health} />
			{/if}
		</section>
	{/if}

	<section aria-label="Resource utilization">
		<SectionTitle>
			Resource utilization
			{#snippet action()}<TimeRangeTabs bind:value={range} />{/snippet}
		</SectionTitle>
		<div class="grid gap-4 md:grid-cols-2 xl:grid-cols-4">
			<ResourceCard
				title="CPU"
				loading={summary.isLoading}
				value={s ? formatPct(s.cpu.usage) : "–"}
				caption={s ? `of ${s.cpu.cores} cores on online nodes` : "Unavailable"}
				{metrics}
				{range}
				series={[{ key: "cpu", label: "CPU", color: "var(--chart-1)" }]}
				format={pct}
				domain={[0, 1]}
			/>
			<ResourceCard
				title="Memory"
				loading={summary.isLoading}
				value={s ? formatPct(ratio(s.memory.used, s.memory.total)) : "–"}
				caption={s ? `${formatBytes(s.memory.used)} of ${formatBytes(s.memory.total)}` : "Unavailable"}
				{metrics}
				{range}
				series={[{ key: "memory", label: "Memory", color: "var(--chart-1)" }]}
				format={pct}
				domain={[0, 1]}
			/>
			<StorageCard summary={s} loading={summary.isLoading} />
			<ResourceCard
				title="Network traffic"
				loading={summary.isLoading}
				value={s ? formatRate(s.network.in + s.network.out) : "–"}
				caption={s ? `${formatRate(s.network.in)} in · ${formatRate(s.network.out)} out` : "Unavailable"}
				{metrics}
				{range}
				series={[
					{ key: "netIn", label: "Incoming", color: "var(--chart-1)" },
					{ key: "netOut", label: "Outgoing", color: "var(--chart-2)" },
				]}
				format={formatRate}
			/>
		</div>
	</section>

	<div class="grid gap-6 xl:grid-cols-3">
		<section aria-label="Infrastructure overview" class="min-w-0 xl:col-span-2">
			<SectionTitle>
				Infrastructure overview
				{#snippet action()}
					<a href="/nodes" class="inline-flex items-center gap-1 text-[13px] font-medium text-primary hover:underline">
						All nodes <ArrowRight class="size-3.5" aria-hidden="true" />
					</a>
				{/snippet}
			</SectionTitle>
			<Card.Root class="overflow-hidden">
				{#if nodes.isLoading}
					<TableSkeleton rows={4} cols={6} />
				{:else if nodes.error && !nodes.data}
					<ErrorState error={nodes.error} onRetry={() => nodes.refetch()} compact />
				{:else}
					<NodesTable nodes={nodes.data ?? []} compact />
				{/if}
			</Card.Root>
		</section>

		<section aria-label="Recent activity" class="min-w-0">
			<SectionTitle>
				Recent activity
				{#snippet action()}
					<a href="/activity" class="inline-flex items-center gap-1 text-[13px] font-medium text-primary hover:underline">
						View all <ArrowRight class="size-3.5" aria-hidden="true" />
					</a>
				{/snippet}
			</SectionTitle>
			<Card.Root>
				<Card.Content class="pt-5">
					{#if activity.error && !activity.data}
						<ErrorState error={activity.error} onRetry={() => activity.refetch()} compact />
					{:else}
						<ActivityList events={activity.data} loading={activity.isLoading} />
					{/if}
				</Card.Content>
			</Card.Root>
		</section>
	</div>
</div>
