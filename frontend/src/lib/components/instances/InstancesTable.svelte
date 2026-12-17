<script lang="ts">
	import { goto } from "$app/navigation";
	import type { Instance, InstanceType } from "#lib/api/types.js";
	import * as Table from "#lib/components/ui/table/index.js";
	import InstanceIcon from "#lib/components/common/InstanceIcon.svelte";
	import SortHeader from "#lib/components/common/SortHeader.svelte";
	import Tag from "#lib/components/common/Tag.svelte";
	import UsageCell from "#lib/components/common/UsageCell.svelte";
	import { formatBytes, formatUptime, ratio } from "#lib/format.js";
	import { instanceHref } from "#lib/instances.js";
	import InstanceActionsMenu from "./InstanceActionsMenu.svelte";
	import InstanceStatus from "./InstanceStatus.svelte";
	import type { SortKey, SortState } from "./sort.js";

	interface Props {
		type: InstanceType;
		rows: Instance[];
		sort: SortState;
		onSort: (key: SortKey) => void;
	}
	let { type, rows, sort, onSort }: Props = $props();

	const open = (i: Instance) => goto(instanceHref(i));
</script>

<Table.Root>
	<Table.Header>
		<Table.Row>
			<SortHeader key="vmid" label={type === "qemu" ? "VMID" : "CTID"} {sort} {onSort} class="w-20" />
			<SortHeader key="name" label="Name" {sort} {onSort} />
			<SortHeader key="node" label="Node" {sort} {onSort} />
			<SortHeader key="status" label="Status" {sort} {onSort} />
			<SortHeader key="cpu" label="CPU" {sort} {onSort} />
			<SortHeader key="memory" label="Memory" {sort} {onSort} />
			<SortHeader key="disk" label={type === "lxc" ? "Root FS" : "Disk"} {sort} {onSort} />
			<SortHeader key="uptime" label="Uptime" {sort} {onSort} />
			<Table.Head class="w-12 text-right"><span class="sr-only">Actions</span></Table.Head>
		</Table.Row>
	</Table.Header>
	<Table.Body>
		{#each rows as i (`${i.type}-${i.vmid}`)}
			{@const on = i.status === "running"}
			<Table.Row class="cursor-pointer hover:bg-foreground/[0.02]" onclick={() => open(i)}>
				<Table.Cell class="tabular text-muted-foreground">{i.vmid}</Table.Cell>
				<Table.Cell>
					<div class="flex items-center gap-2.5">
						<InstanceIcon type={i.type} class="size-7 [&_svg]:size-3.5" />
						<div class="min-w-0">
							<!-- The name is the keyboard target; the whole row is a mouse convenience. -->
							<a
								href={instanceHref(i)}
								onclick={(e) => e.stopPropagation()}
								class="font-medium hover:text-primary">{i.name}</a
							>
							<div class="flex items-center gap-1.5 text-[12px] text-muted-foreground">
								<span class="max-w-[160px] truncate">{i.os}</span>
								{#if i.tags[0]}<Tag>{i.tags[0]}</Tag>{/if}
							</div>
						</div>
					</div>
				</Table.Cell>
				<Table.Cell class="text-foreground/80">{i.node}</Table.Cell>
				<Table.Cell><InstanceStatus instance={i} /></Table.Cell>
				<Table.Cell>
					<UsageCell value={i.cpu.usage} detail={`${i.cpu.cores} vCPU`} muted={!on} label="CPU usage" />
				</Table.Cell>
				<Table.Cell>
					<UsageCell
						value={ratio(i.memory.used, i.memory.total)}
						detail={on ? `${formatBytes(i.memory.used)} / ${formatBytes(i.memory.total)}` : undefined}
						muted={!on}
						label="Memory usage"
					/>
				</Table.Cell>
				<Table.Cell>
					<UsageCell
						value={ratio(i.disk.used, i.disk.total)}
						detail={formatBytes(i.disk.total)}
						label={type === "lxc" ? "Root FS usage" : "Disk usage"}
					/>
				</Table.Cell>
				<Table.Cell class="tabular text-foreground/80">
					{#if on}{formatUptime(i.uptime)}{:else}<span class="text-muted-foreground">–</span>{/if}
				</Table.Cell>
				<Table.Cell class="text-right"><InstanceActionsMenu instance={i} /></Table.Cell>
			</Table.Row>
		{/each}
	</Table.Body>
</Table.Root>
