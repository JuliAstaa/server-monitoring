<script lang="ts">
	import { ChevronRight, CircleCheck, CircleX, TriangleAlert } from "@lucide/svelte";
	import type { ClusterSummary } from "#lib/api/types.js";
	import * as Card from "#lib/components/ui/card/index.js";
	import { Skeleton } from "#lib/components/ui/skeleton/index.js";
	import EmptyState from "#lib/components/common/EmptyState.svelte";
	import ErrorState from "#lib/components/common/ErrorState.svelte";

	interface QueryLike {
		data?: ClusterSummary;
		error: unknown;
		refetch: () => unknown;
	}
	let { summary }: { summary: QueryLike } = $props();

	const issues = $derived(summary.data?.health.issues);
</script>

<Card.Root class="min-w-0">
	<Card.Header>
		<Card.Title>Active alerts</Card.Title>
		<a href="/settings?section=monitoring" class="text-[12px] font-medium text-primary hover:underline">Thresholds</a>
	</Card.Header>
	<Card.Content>
		{#if !issues}
			{#if summary.error}
				<ErrorState error={summary.error} onRetry={() => summary.refetch()} compact />
			{:else}
				<div class="space-y-3">
					{#each { length: 3 }, i (i)}<Skeleton class="h-12 w-full" />{/each}
				</div>
			{/if}
		{:else if issues.length === 0}
			<EmptyState
				icon={CircleCheck}
				title="No active alerts"
				description="Everything is within your configured thresholds."
				compact
			/>
		{:else}
			<ul class="flex flex-col gap-2">
				{#each issues as a (a.id)}
					{@const critical = a.level === "critical"}
					<li>
						<a
							href={a.href ?? "#"}
							class="flex items-center gap-3 rounded-lg border border-border p-3 hover:border-foreground/15"
						>
							{#if critical}
								<CircleX class="size-4 shrink-0 text-danger" aria-hidden="true" />
							{:else}
								<TriangleAlert class="size-4 shrink-0 text-warning" aria-hidden="true" />
							{/if}
							<span class="min-w-0 flex-1">
								<span class="block text-[13px] font-medium">{a.title}</span>
								<span class="block truncate text-[12px] text-muted-foreground">
									<span class={critical ? "text-danger" : ""}>{critical ? "Critical" : "Warning"}</span>
									· <span class="font-mono">{a.resource}</span>
								</span>
							</span>
							<ChevronRight class="size-4 text-muted-foreground" aria-hidden="true" />
						</a>
					</li>
				{/each}
			</ul>
		{/if}
	</Card.Content>
</Card.Root>
