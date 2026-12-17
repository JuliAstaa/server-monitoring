<script lang="ts">
	import type { ActivityEvent } from "#lib/api/types.js";
	import * as Table from "#lib/components/ui/table/index.js";
	import StatusLabel from "#lib/components/common/StatusLabel.svelte";
	import { resultSpec } from "#lib/components/common/status.js";
	import { formatDateTime, formatRelative } from "#lib/format.js";
	import { clock } from "#lib/state/clock.svelte.js";
	import { ACTION_LABELS, RESOURCE_ICON, RESOURCE_LABEL } from "./activity.js";

	let { events }: { events: ActivityEvent[] } = $props();
</script>

<Table.Root>
	<Table.Header>
		<Table.Row>
			<Table.Head>Timestamp</Table.Head>
			<Table.Head>User</Table.Head>
			<Table.Head>Resource</Table.Head>
			<Table.Head>Action</Table.Head>
			<Table.Head>Result</Table.Head>
			<Table.Head>Details</Table.Head>
		</Table.Row>
	</Table.Header>
	<Table.Body>
		{#each events as e (e.id)}
			{@const Icon = RESOURCE_ICON[e.resourceType]}
			<Table.Row>
				<Table.Cell class="whitespace-nowrap">
					<time datetime={e.timestamp} class="tabular block">{formatDateTime(e.timestamp)}</time>
					<div class="text-[12px] text-muted-foreground">{formatRelative(e.timestamp, clock.now)}</div>
				</Table.Cell>
				<Table.Cell class="font-mono text-[12px] text-foreground/80">{e.user}</Table.Cell>
				<Table.Cell>
					<div class="flex items-center gap-2">
						<Icon class="size-4 shrink-0 text-muted-foreground" aria-hidden="true" />
						<div class="min-w-0">
							<div class="font-medium">{e.resourceName}</div>
							<div class="text-[12px] text-muted-foreground">
								{RESOURCE_LABEL[e.resourceType]}{e.resourceType === "vm" || e.resourceType === "lxc" ? ` ${e.resourceId}` : ""}
							</div>
						</div>
					</div>
				</Table.Cell>
				<Table.Cell>
					<span class="rounded-md bg-foreground/[0.05] px-1.5 py-0.5 text-[12px] font-medium whitespace-nowrap text-foreground/80">
						{ACTION_LABELS[e.action] ?? e.action}
					</span>
				</Table.Cell>
				<Table.Cell><StatusLabel spec={resultSpec(e.result)} /></Table.Cell>
				<Table.Cell class="text-foreground/75">
					<div class="max-w-[420px] truncate" title={e.message}>{e.message}</div>
				</Table.Cell>
			</Table.Row>
		{/each}
	</Table.Body>
</Table.Root>
