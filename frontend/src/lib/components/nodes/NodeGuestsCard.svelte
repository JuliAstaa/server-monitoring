<script lang="ts">
	import { untrack } from "svelte";
	import { goto } from "$app/navigation";
	import * as Card from "#lib/components/ui/card/index.js";
	import * as Table from "#lib/components/ui/table/index.js";
	import EmptyState from "#lib/components/common/EmptyState.svelte";
	import ErrorState from "#lib/components/common/ErrorState.svelte";
	import InstanceIcon from "#lib/components/common/InstanceIcon.svelte";
	import InstanceTypeBadge from "#lib/components/common/InstanceTypeBadge.svelte";
	import TableSkeleton from "#lib/components/common/TableSkeleton.svelte";
	import UsageCell from "#lib/components/common/UsageCell.svelte";
	import InstanceStatus from "#lib/components/instances/InstanceStatus.svelte";
	import { ratio } from "#lib/format.js";
	import { instanceHref } from "#lib/instances.js";
	import { createInstancesQuery } from "#lib/queries/index.js";

	let { node }: { node: string } = $props();
	// The parent remounts this component (via {#key}) when the target changes, so the query
	// identity is captured once. Reading props inside the getters would race route teardown.
	const nodeName = untrack(() => node);
	const guests = createInstancesQuery(() => ({ node: nodeName }));
	const rows = $derived([...(guests.data ?? [])].sort((a, b) => a.vmid - b.vmid));
</script>

<Card.Root class="min-w-0 overflow-hidden">
	<Card.Header>
		<Card.Title>Instances on {node}</Card.Title>
		{#if guests.data}<span class="text-[12px] text-muted-foreground">{rows.length} total</span>{/if}
	</Card.Header>
	{#if guests.isLoading}
		<TableSkeleton rows={5} cols={5} />
	{:else if guests.error && !guests.data}
		<ErrorState error={guests.error} onRetry={() => guests.refetch()} compact />
	{:else if rows.length === 0}
		<EmptyState title="No instances on this node" description="VMs and containers placed on this node will appear here." compact />
	{:else}
		<Table.Root>
			<Table.Header>
				<Table.Row>
					<Table.Head>Name</Table.Head>
					<Table.Head>Type</Table.Head>
					<Table.Head>Status</Table.Head>
					<Table.Head>CPU</Table.Head>
					<Table.Head>Memory</Table.Head>
				</Table.Row>
			</Table.Header>
			<Table.Body>
				{#each rows as i (`${i.type}-${i.vmid}`)}
					{@const on = i.status === "running"}
					<Table.Row class="cursor-pointer hover:bg-foreground/[0.02]" onclick={() => goto(instanceHref(i))}>
						<Table.Cell>
							<div class="flex items-center gap-2.5">
								<InstanceIcon type={i.type} class="size-7 [&_svg]:size-3.5" />
								<a href={instanceHref(i)} onclick={(e) => e.stopPropagation()} class="font-medium hover:text-primary">{i.name}</a>
								<span class="tabular text-[12px] text-muted-foreground">{i.vmid}</span>
							</div>
						</Table.Cell>
						<Table.Cell><InstanceTypeBadge type={i.type} /></Table.Cell>
						<Table.Cell><InstanceStatus instance={i} /></Table.Cell>
						<Table.Cell><UsageCell value={i.cpu.usage} muted={!on} label="CPU usage" /></Table.Cell>
						<Table.Cell>
							<UsageCell value={ratio(i.memory.used, i.memory.total)} muted={!on} label="Memory usage" />
						</Table.Cell>
					</Table.Row>
				{/each}
			</Table.Body>
		</Table.Root>
	{/if}
</Card.Root>
