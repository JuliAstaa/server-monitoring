<script lang="ts">
	import type { InstanceDetail } from "#lib/api/types.js";
	import * as Card from "#lib/components/ui/card/index.js";
	import * as Table from "#lib/components/ui/table/index.js";
	import StatusLabel from "#lib/components/common/StatusLabel.svelte";
	import { formatBytes } from "#lib/format.js";

	/** Network interfaces and storage configuration tables. */
	let { inst }: { inst: InstanceDetail } = $props();
	const isLxc = $derived(inst.type === "lxc");
</script>

<Card.Root class="min-w-0 overflow-hidden">
	<Card.Header><Card.Title>Network interfaces</Card.Title></Card.Header>
	{#if inst.networks.length === 0}
		<p class="px-5 pb-5 text-[13px] text-muted-foreground">No network interfaces configured.</p>
	{:else}
		<Table.Root>
			<Table.Header>
				<Table.Row>
					<Table.Head>Interface</Table.Head>
					<Table.Head>Bridge</Table.Head>
					<Table.Head>Model</Table.Head>
					<Table.Head>MAC</Table.Head>
					<Table.Head>IP address</Table.Head>
					<Table.Head>Firewall</Table.Head>
				</Table.Row>
			</Table.Header>
			<Table.Body>
				{#each inst.networks as n (n.id)}
					<Table.Row>
						<Table.Cell class="font-medium">{n.id}</Table.Cell>
						<Table.Cell>
							{n.bridge}{#if n.vlanTag}<span class="text-muted-foreground">{` · VLAN ${n.vlanTag}`}</span>{/if}
						</Table.Cell>
						<Table.Cell class="text-foreground/80">{n.model}</Table.Cell>
						<Table.Cell class="font-mono text-[12px] text-foreground/80">{n.mac}</Table.Cell>
						<Table.Cell class="font-mono text-[12px]">{n.ip ?? "DHCP"}</Table.Cell>
						<Table.Cell>
							<StatusLabel
								spec={n.firewall
									? { tone: "success", label: "On", marker: "dot" }
									: { tone: "neutral", label: "Off", marker: "ring" }}
								subtle
							/>
						</Table.Cell>
					</Table.Row>
				{/each}
			</Table.Body>
		</Table.Root>
	{/if}
</Card.Root>

<Card.Root class="min-w-0 overflow-hidden">
	<Card.Header><Card.Title>Storage configuration</Card.Title></Card.Header>
	{#if inst.disks.length === 0}
		<p class="px-5 pb-5 text-[13px] text-muted-foreground">No disks configured.</p>
	{:else}
		<Table.Root>
			<Table.Header>
				<Table.Row>
					<Table.Head>Device</Table.Head>
					<Table.Head>Storage</Table.Head>
					<Table.Head class="text-right">Size</Table.Head>
					<Table.Head>{isLxc ? "Mount point" : "Format"}</Table.Head>
					<Table.Head>Options</Table.Head>
				</Table.Row>
			</Table.Header>
			<Table.Body>
				{#each inst.disks as d (d.id)}
					{@const opts = [d.cache && `cache=${d.cache}`, d.ssd && "ssd=1"].filter(Boolean).join(", ")}
					<Table.Row>
						<Table.Cell class="font-medium">{d.id}</Table.Cell>
						<Table.Cell><a href="/storage" class="hover:text-primary">{d.storage}</a></Table.Cell>
						<Table.Cell class="tabular text-right">{formatBytes(d.size)}</Table.Cell>
						<Table.Cell class="font-mono text-[12px]">{(isLxc ? d.mountPoint : d.format) ?? "–"}</Table.Cell>
						<Table.Cell class="text-[12px] text-muted-foreground">{opts || "–"}</Table.Cell>
					</Table.Row>
				{/each}
			</Table.Body>
		</Table.Root>
	{/if}
</Card.Root>
