<script lang="ts">
	import { ScrollText } from "@lucide/svelte";
	import type { ActivityEvent } from "#lib/api/types.js";
	import { Skeleton } from "#lib/components/ui/skeleton/index.js";
	import EmptyState from "#lib/components/common/EmptyState.svelte";
	import ResultIcon from "#lib/components/common/ResultIcon.svelte";
	import { formatDateTime, formatRelative } from "#lib/format.js";
	import { clock } from "#lib/state/clock.svelte.js";

	/** Compact vertical timeline of recent events (Overview, instance detail). */
	interface Props {
		events?: ActivityEvent[];
		loading?: boolean;
		emptyText?: string;
	}
	let { events, loading = false, emptyText = "No recent activity" }: Props = $props();
</script>

{#if loading}
	<ul class="flex flex-col gap-4 py-1" aria-busy="true" aria-label="Loading activity">
		{#each { length: 5 }, i (i)}
			<li class="flex gap-3">
				<Skeleton class="size-4 rounded-full" />
				<div class="flex-1 space-y-1.5">
					<Skeleton class="h-3.5 w-3/4" />
					<Skeleton class="h-3 w-1/3" />
				</div>
			</li>
		{/each}
	</ul>
{:else if !events?.length}
	<EmptyState
		icon={ScrollText}
		title={emptyText}
		description="Events from Proxmox tasks and alerts will show up here."
		compact
	/>
{:else}
	<ol class="relative flex flex-col">
		{#each events as e, idx (e.id)}
			<li class="relative flex gap-3 pb-4 last:pb-0">
				{#if idx < events.length - 1}
					<span aria-hidden="true" class="absolute top-5 bottom-0 left-[7.5px] w-px bg-border"></span>
				{/if}
				<ResultIcon result={e.result} class="relative mt-0.5 bg-surface" />
				<div class="min-w-0 flex-1">
					<p class="text-[13px] leading-5 text-foreground">{e.message}</p>
					<p class="mt-0.5 truncate text-[12px] text-muted-foreground">{e.resourceName} · {e.user}</p>
				</div>
				<time
					class="tabular shrink-0 text-[12px] text-muted-foreground"
					datetime={e.timestamp}
					title={formatDateTime(e.timestamp)}
				>
					{formatRelative(e.timestamp, clock.now)}
				</time>
			</li>
		{/each}
	</ol>
{/if}
