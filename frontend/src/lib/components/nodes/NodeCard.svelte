<script lang="ts">
	import { Box, Monitor, Server } from "@lucide/svelte";
	import type { ProxmoxNode } from "#lib/api/types.js";
	import * as Card from "#lib/components/ui/card/index.js";
	import StatusLabel from "#lib/components/common/StatusLabel.svelte";
	import UsageBar from "#lib/components/common/UsageBar.svelte";
	import { nodeStatusSpec } from "#lib/components/common/status.js";
	import { formatBytes, formatPct, formatUptime, ratio } from "#lib/format.js";
	import { cn } from "#lib/utils.js";

	let { node: n }: { node: ProxmoxNode } = $props();

	const on = $derived(n.status === "online");
	const meters = $derived([
		{ label: "CPU", value: on ? n.cpu.usage : null, detail: `${n.cpu.cores} cores` },
		{
			label: "Memory",
			value: on ? ratio(n.memory.used, n.memory.total) : null,
			detail: on
				? `${formatBytes(n.memory.used, 0)} / ${formatBytes(n.memory.total, 0)}`
				: formatBytes(n.memory.total, 0),
		},
	]);
</script>

<a href={`/nodes/${encodeURIComponent(n.name)}`} class="group block rounded-card focus-visible:ring-2 focus-visible:ring-ring/40 focus-visible:outline-none">
	<Card.Root
		class={cn(
			"flex h-full flex-col gap-4 p-5 transition-colors group-hover:border-foreground/15",
			!on && "bg-surface-muted"
		)}
	>
		<div class="flex items-start justify-between gap-2">
			<div class="flex min-w-0 items-center gap-3">
				<span class="flex size-9 shrink-0 items-center justify-center rounded-lg bg-foreground/[0.05] text-foreground/60">
					<Server class="size-4" aria-hidden="true" />
				</span>
				<div class="min-w-0">
					<div class="font-medium group-hover:text-primary">{n.name}</div>
					<div class="tabular truncate text-[12px] text-muted-foreground">{n.ip} · PVE {n.pveVersion}</div>
				</div>
			</div>
			<StatusLabel spec={nodeStatusSpec(n.status)} />
		</div>
		<div class="space-y-3">
			{#each meters as m (m.label)}
				<div>
					<div class="mb-1.5 flex items-baseline justify-between gap-2 text-[12px]">
						<span class="text-muted-foreground">{m.label}</span>
						<span class="tabular truncate">
							<span class="font-medium">{m.value === null ? "–" : formatPct(m.value)}</span>
							<span class="text-muted-foreground">· {m.detail}</span>
						</span>
					</div>
					<UsageBar value={m.value ?? 0} label={`${m.label} usage`} />
				</div>
			{/each}
		</div>
		<div class="mt-auto grid grid-cols-3 gap-2 border-t border-border pt-3 text-[12px]">
			<div>
				<div class="text-muted-foreground">Uptime</div>
				<div class="tabular font-medium">{on ? formatUptime(n.uptime) : "–"}</div>
			</div>
			<div>
				<div class="flex items-center gap-1 text-muted-foreground">
					<Monitor class="size-3" aria-hidden="true" /> VMs
				</div>
				<div class="tabular font-medium">
					{n.runningVms}<span class="font-normal text-muted-foreground">{` / ${n.totalVms}`}</span>
				</div>
			</div>
			<div>
				<div class="flex items-center gap-1 text-muted-foreground">
					<Box class="size-3" aria-hidden="true" /> LXC
				</div>
				<div class="tabular font-medium">
					{n.runningLxc}<span class="font-normal text-muted-foreground">{` / ${n.totalLxc}`}</span>
				</div>
			</div>
		</div>
	</Card.Root>
</a>
