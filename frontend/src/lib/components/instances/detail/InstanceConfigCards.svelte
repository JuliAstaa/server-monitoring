<script lang="ts">
	import type { InstanceDetail } from "#lib/api/types.js";
	import * as Card from "#lib/components/ui/card/index.js";
	import KeyValue from "#lib/components/common/KeyValue.svelte";
	import Tag from "#lib/components/common/Tag.svelte";
	import { formatBytes } from "#lib/format.js";

	/** General information + hardware configuration (VM and LXC differ). */
	let { inst }: { inst: InstanceDetail } = $props();

	const isLxc = $derived(inst.type === "lxc");
	const c = $derived(inst.config);
	const mb = (v: number) => formatBytes(v * 1024 * 1024);

	type Items = Parameters<typeof KeyValue>[1]["items"];
	const general = $derived<Items>([
		["Name", inst.name],
		[isLxc ? "Container ID" : "VM ID", vmid],
		["Type", isLxc ? "LXC container" : "QEMU/KVM virtual machine"],
		["Node", nodeLink],
		["Operating system", inst.os],
		["Primary IP", inst.ip ? ip : "–"],
		["Tags", inst.tags.length ? tags : "–"],
		["Start at boot", c.onBoot ? "Yes" : "No"],
		["Protection", c.protection ? "Enabled" : "Disabled"],
		[
			"Created",
			inst.createdAt
				? new Date(inst.createdAt).toLocaleDateString(undefined, { year: "numeric", month: "short", day: "numeric" })
				: "–",
		],
		...(inst.description ? ([["Notes", inst.description]] as Items) : []),
	]);

	const hardware = $derived<Items>(
		isLxc
			? [
					["Cores", c.cores],
					["Memory", mb(c.memoryMb)],
					["Swap", `${c.swapMb ?? 0} MB`],
					["Architecture", c.arch],
					["Unprivileged", c.unprivileged ? "Yes" : "No"],
					["Features", c.features?.join(", ") || "–"],
					["OS type", c.osType],
				]
			: [
					["Processors", `${c.sockets} socket${c.sockets === 1 ? "" : "s"} × ${c.cores} cores`],
					["CPU type", c.cpuType ? cpuType : "–"],
					["Memory", mb(c.memoryMb)],
					["Ballooning minimum", c.balloonMb ? mb(c.balloonMb) : "Off"],
					["BIOS", c.bios === "ovmf" ? "OVMF (UEFI)" : "SeaBIOS"],
					["Machine", c.machine],
					["SCSI controller", c.scsiController],
					["QEMU guest agent", c.agent ? "Enabled" : "Disabled"],
				]
	);
</script>

{#snippet vmid()}<span class="tabular">{inst.vmid}</span>{/snippet}
{#snippet nodeLink()}
	<a href={`/nodes/${encodeURIComponent(inst.node)}`} class="text-primary hover:underline">{inst.node}</a>
{/snippet}
{#snippet ip()}<span class="font-mono text-[12px]">{inst.ip}</span>{/snippet}
{#snippet cpuType()}<span class="font-mono text-[12px]">{c.cpuType}</span>{/snippet}
{#snippet tags()}
	<span class="inline-flex flex-wrap justify-end gap-1">
		{#each inst.tags as t (t)}<Tag>{t}</Tag>{/each}
	</span>
{/snippet}

<Card.Root>
	<Card.Header><Card.Title>General information</Card.Title></Card.Header>
	<Card.Content><KeyValue items={general} /></Card.Content>
</Card.Root>
<Card.Root>
	<Card.Header><Card.Title>Hardware configuration</Card.Title></Card.Header>
	<Card.Content><KeyValue items={hardware} /></Card.Content>
</Card.Root>
