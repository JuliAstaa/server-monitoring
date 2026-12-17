<script lang="ts">
	import { goto } from "$app/navigation";
	import type { Instance } from "#lib/api/types.js";
	import UsageBar from "#lib/components/common/UsageBar.svelte";
	import { formatPct, formatUptime, ratio } from "#lib/format.js";
	import { instanceHref } from "#lib/instances.js";
	import InstanceIcon from "#lib/components/common/InstanceIcon.svelte";
	import InstanceActionsMenu from "./InstanceActionsMenu.svelte";
	import InstanceStatus from "./InstanceStatus.svelte";

	let { instance: i }: { instance: Instance } = $props();

	const on = $derived(i.status === "running");
	const meters = $derived([
		{ label: "CPU", value: i.cpu.usage, show: on },
		{ label: "Memory", value: ratio(i.memory.used, i.memory.total), show: on },
		{ label: i.type === "lxc" ? "Root FS" : "Disk", value: ratio(i.disk.used, i.disk.total), show: true },
	]);
	const open = () => goto(instanceHref(i));
</script>

<div
	role="link"
	tabindex="0"
	aria-label={`Open ${i.name}`}
	onclick={open}
	onkeydown={(e) => e.key === "Enter" && e.target === e.currentTarget && open()}
	class="cursor-pointer rounded-xl border border-border bg-surface p-4 transition-colors hover:border-foreground/15 focus-visible:ring-2 focus-visible:ring-ring/40 focus-visible:outline-none"
>
	<div class="flex items-start justify-between gap-2">
		<div class="flex min-w-0 items-center gap-2.5">
			<InstanceIcon type={i.type} />
			<div class="min-w-0">
				<div class="truncate font-medium">{i.name}</div>
				<div class="tabular text-[12px] text-muted-foreground">{i.vmid} · {i.node}</div>
			</div>
		</div>
		<InstanceActionsMenu instance={i} />
	</div>
	<div class="mt-3 flex items-center justify-between">
		<InstanceStatus instance={i} />
		<span class="tabular text-[12px] text-muted-foreground">{on ? formatUptime(i.uptime) : ""}</span>
	</div>
	<div class="mt-4 grid grid-cols-3 gap-3">
		{#each meters as m (m.label)}
			<div>
				<div class="mb-1 flex justify-between text-[11px]">
					<span class="text-muted-foreground">{m.label}</span>
					<span class="tabular">{m.show ? formatPct(m.value) : "–"}</span>
				</div>
				<UsageBar value={m.show ? m.value : 0} label={`${m.label} usage`} />
			</div>
		{/each}
	</div>
</div>
