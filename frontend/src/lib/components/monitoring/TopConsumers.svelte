<script lang="ts">
	import type { Instance } from "#lib/api/types.js";
	import * as Card from "#lib/components/ui/card/index.js";
	import { Skeleton } from "#lib/components/ui/skeleton/index.js";
	import * as Tabs from "#lib/components/ui/tabs/index.js";
	import EmptyState from "#lib/components/common/EmptyState.svelte";
	import ErrorState from "#lib/components/common/ErrorState.svelte";
	import InstanceIcon from "#lib/components/common/InstanceIcon.svelte";
	import UsageBar from "#lib/components/common/UsageBar.svelte";
	import { formatBytes, formatPct, ratio } from "#lib/format.js";
	import { instanceHref } from "#lib/instances.js";

	interface QueryLike {
		data?: Instance[];
		isLoading: boolean;
		error: unknown;
		refetch: () => unknown;
	}
	let { instances }: { instances: QueryLike } = $props();

	let by = $state<"cpu" | "memory">("cpu");

	/** Top 7 running instances by the selected resource. */
	const top = $derived(
		(instances.data ?? [])
			.filter((i) => i.status === "running")
			.map((i) => ({ i, v: by === "cpu" ? i.cpu.usage : ratio(i.memory.used, i.memory.total) }))
			.sort((a, b) => b.v - a.v)
			.slice(0, 7)
	);
</script>

<Card.Root class="min-w-0">
	<Card.Header class="items-center">
		<Card.Title>Top consumers</Card.Title>
		<Tabs.Root bind:value={by}>
			<Tabs.List aria-label="Rank by">
				<Tabs.Trigger value="cpu">CPU</Tabs.Trigger>
				<Tabs.Trigger value="memory">Memory</Tabs.Trigger>
			</Tabs.List>
		</Tabs.Root>
	</Card.Header>
	<Card.Content>
		{#if instances.isLoading}
			<div class="space-y-4">
				{#each { length: 6 }, i (i)}<Skeleton class="h-8 w-full" />{/each}
			</div>
		{:else if instances.error && !instances.data}
			<ErrorState error={instances.error} onRetry={() => instances.refetch()} compact />
		{:else if top.length === 0}
			<EmptyState
				title="No running instances"
				description="Start a VM or container to see its resource usage here."
				compact
			/>
		{:else}
			<ol class="flex flex-col gap-3">
				{#each top as { i, v } (`${i.type}-${i.vmid}`)}
					<li>
						<a
							href={instanceHref(i)}
							class="grid grid-cols-[minmax(0,1.2fr)_minmax(0,2fr)_auto] items-center gap-4 rounded-lg px-1 py-1 hover:bg-foreground/[0.02]"
						>
							<span class="flex min-w-0 items-center gap-2.5">
								<InstanceIcon type={i.type} class="size-7 [&_svg]:size-3.5" />
								<span class="min-w-0">
									<span class="block truncate text-[13px] font-medium">{i.name}</span>
									<span class="tabular block text-[12px] text-muted-foreground">{i.vmid} · {i.node}</span>
								</span>
							</span>
							<UsageBar value={v} label={`${i.name} ${by === "cpu" ? "CPU" : "memory"} usage`} />
							<span class="tabular w-24 text-right text-[13px]">
								{formatPct(v)}
								<span class="block text-[11px] text-muted-foreground">
									{by === "cpu" ? `${i.cpu.cores} vCPU` : formatBytes(i.memory.used)}
								</span>
							</span>
						</a>
					</li>
				{/each}
			</ol>
		{/if}
	</Card.Content>
</Card.Root>
