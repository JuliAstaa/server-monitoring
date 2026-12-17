<script lang="ts">
	import type { NetworkInterface } from "#lib/api/types.js";
	import * as Table from "#lib/components/ui/table/index.js";
	import StatusLabel from "#lib/components/common/StatusLabel.svelte";
	import { formatRate } from "#lib/format.js";

	let { rows }: { rows: NetworkInterface[] } = $props();

	const TYPE_LABEL = { bridge: "Bridge", eth: "Ethernet", bond: "Bond", vlan: "VLAN" } as const;
	const speed = (mbps: number) => (mbps >= 1000 ? `${mbps / 1000} Gb/s` : `${mbps} Mb/s`);
</script>

<Table.Root>
	<Table.Header>
		<Table.Row>
			<Table.Head>Interface</Table.Head>
			<Table.Head>Node</Table.Head>
			<Table.Head>Type</Table.Head>
			<Table.Head>Status</Table.Head>
			<Table.Head>Address</Table.Head>
			<Table.Head>Ports / bridge info</Table.Head>
			<Table.Head class="text-right">MTU</Table.Head>
			<Table.Head class="text-right">Incoming</Table.Head>
			<Table.Head class="text-right">Outgoing</Table.Head>
		</Table.Row>
	</Table.Header>
	<Table.Body>
		{#each rows as i (i.id)}
			{@const up = i.status === "up"}
			<Table.Row>
				<Table.Cell>
					<div class="font-medium">{i.name}</div>
					{#if i.comment}<div class="text-[12px] text-muted-foreground">{i.comment}</div>{/if}
				</Table.Cell>
				<Table.Cell class="text-foreground/80">{i.node}</Table.Cell>
				<Table.Cell>
					<span class="text-foreground/80">{TYPE_LABEL[i.type]}</span>{#if i.speedMbps}<span
							class="text-[12px] text-muted-foreground">{` · ${speed(i.speedMbps)}`}</span
						>{/if}
				</Table.Cell>
				<Table.Cell>
					<StatusLabel
						spec={up
							? { tone: "success", label: "Up", marker: "dot" }
							: { tone: "danger", label: "Down", marker: "crit" }}
					/>
				</Table.Cell>
				<Table.Cell class="font-mono text-[12px]">
					{#if i.cidr}{i.cidr}{:else}<span class="font-sans text-muted-foreground">–</span>{/if}
					{#if i.gateway}<div class="text-muted-foreground">gw {i.gateway}</div>{/if}
				</Table.Cell>
				<Table.Cell class="text-[12px] text-foreground/80">
					{i.ports?.length ? `${i.ports.join(", ")}${i.vlanAware ? " · VLAN aware" : ""}` : "–"}
				</Table.Cell>
				<Table.Cell class="tabular text-right">{i.mtu}</Table.Cell>
				<Table.Cell class="tabular text-right">{up ? formatRate(i.rxRate) : "–"}</Table.Cell>
				<Table.Cell class="tabular text-right">{up ? formatRate(i.txRate) : "–"}</Table.Cell>
			</Table.Row>
		{/each}
	</Table.Body>
</Table.Root>
