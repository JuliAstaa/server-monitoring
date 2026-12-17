<script lang="ts">
	import { goto } from "$app/navigation";
	import { Server } from "@lucide/svelte";
	import type { ProxmoxNode } from "#lib/api/types.js";
	import * as Table from "#lib/components/ui/table/index.js";
	import StatusLabel from "#lib/components/common/StatusLabel.svelte";
	import UsageCell from "#lib/components/common/UsageCell.svelte";
	import { nodeStatusSpec } from "#lib/components/common/status.js";
	import { formatBytes, formatUptime, ratio } from "#lib/format.js";
	import { cn } from "#lib/utils.js";

	/** `compact` merges the VM and LXC columns into one "Guests" column (Overview). */
	let { nodes, compact = false }: { nodes: ProxmoxNode[]; compact?: boolean } = $props();

	function open(name: string) {
		goto(`/nodes/${encodeURIComponent(name)}`);
	}
</script>

<Table.Root>
	<Table.Header>
		<Table.Row>
			<Table.Head>Node</Table.Head>
			<Table.Head>Status</Table.Head>
			<Table.Head>CPU</Table.Head>
			<Table.Head>Memory</Table.Head>
			<Table.Head>Uptime</Table.Head>
			{#if compact}
				<Table.Head class="text-right">Guests</Table.Head>
			{:else}
				<Table.Head class="text-right">VMs</Table.Head>
				<Table.Head class="text-right">LXC</Table.Head>
			{/if}
		</Table.Row>
	</Table.Header>
	<Table.Body>
		{#each nodes as n (n.name)}
			{@const on = n.status === "online"}
			<Table.Row
				class="cursor-pointer hover:bg-foreground/[0.02] focus-visible:bg-foreground/[0.03] focus-visible:outline-none"
				tabindex={0}
				aria-label={`Open node ${n.name}`}
				onclick={() => open(n.name)}
				onkeydown={(e: KeyboardEvent) => {
					if (e.key === "Enter") open(n.name);
				}}
			>
				<Table.Cell>
					<div class="flex items-center gap-2.5">
						<span
							class={cn(
								"flex size-7 shrink-0 items-center justify-center rounded-lg bg-foreground/[0.05] text-foreground/60",
								!on && "opacity-60"
							)}
						>
							<Server class="size-3.5" aria-hidden="true" />
						</span>
						<div class="min-w-0">
							<div class="font-medium">{n.name}</div>
							<div class="tabular text-[12px] text-muted-foreground">{n.ip}</div>
						</div>
					</div>
				</Table.Cell>
				<Table.Cell><StatusLabel spec={nodeStatusSpec(n.status)} /></Table.Cell>
				<Table.Cell>
					<UsageCell value={n.cpu.usage} detail={`${n.cpu.cores} cores`} muted={!on} label="CPU usage" />
				</Table.Cell>
				<Table.Cell>
					<UsageCell
						value={ratio(n.memory.used, n.memory.total)}
						detail={on ? `${formatBytes(n.memory.used, 0)} / ${formatBytes(n.memory.total, 0)}` : undefined}
						muted={!on}
						label="Memory usage"
					/>
				</Table.Cell>
				<Table.Cell class="tabular text-foreground/80">
					{#if on}{formatUptime(n.uptime)}{:else}<span class="text-muted-foreground">–</span>{/if}
				</Table.Cell>
				{#if compact}
					<Table.Cell class="tabular text-right">
						{n.runningVms + n.runningLxc}<span class="text-muted-foreground">{" / "}{n.totalVms + n.totalLxc}</span>
					</Table.Cell>
				{:else}
					<Table.Cell class="tabular text-right">
						{n.runningVms}<span class="text-muted-foreground">{" / "}{n.totalVms}</span>
					</Table.Cell>
					<Table.Cell class="tabular text-right">
						{n.runningLxc}<span class="text-muted-foreground">{" / "}{n.totalLxc}</span>
					</Table.Cell>
				{/if}
			</Table.Row>
		{/each}
	</Table.Body>
</Table.Root>
