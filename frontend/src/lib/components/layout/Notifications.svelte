<script lang="ts">
	import { Bell } from "@lucide/svelte";
	import * as DropdownMenu from "#lib/components/ui/dropdown-menu/index.js";
	import { buttonVariants } from "#lib/components/ui/button/index.js";
	import ResultIcon from "#lib/components/common/ResultIcon.svelte";
	import { createActivityQuery } from "#lib/queries/index.js";
	import { formatRelative } from "#lib/format.js";
	import { cn } from "#lib/utils.js";

	const activity = createActivityQuery(() => ({ limit: 60 }));
	// Prototype behaviour: anything from the last 3h counts as unread until the menu is opened.
	let seenAt = $state(Date.now() - 3 * 3600_000);

	const alerts = $derived(
		(activity.data ?? []).filter((e) => e.result === "failed" || e.result === "warning").slice(0, 6)
	);
	const unread = $derived(alerts.filter((a) => new Date(a.timestamp).getTime() > seenAt).length);
</script>

<DropdownMenu.Root onOpenChange={(o) => !o && (seenAt = Date.now())}>
	<DropdownMenu.Trigger
		class={cn(buttonVariants({ variant: "ghost", size: "icon" }), "relative")}
		aria-label={`Notifications${unread ? `, ${unread} unread` : ""}`}
	>
		<Bell class="text-foreground/70" />
		{#if unread > 0}
			<span class="absolute top-2 right-2 size-2 rounded-full bg-danger ring-2 ring-surface"></span>
		{/if}
	</DropdownMenu.Trigger>
	<DropdownMenu.Content align="end" class="w-[340px] p-0">
		<div class="flex items-center justify-between border-b border-border px-3.5 py-3">
			<span class="text-[13px] font-medium">Notifications</span>
			{#if unread > 0}<span class="text-[12px] text-muted-foreground">{unread} new</span>{/if}
		</div>
		<div class="max-h-96 overflow-y-auto p-1">
			{#if alerts.length === 0}
				<p class="px-3 py-8 text-center text-[13px] text-muted-foreground">You're all caught up.</p>
			{/if}
			{#each alerts as a (a.id)}
				<DropdownMenu.Item class="items-start gap-3 px-2.5 py-2.5">
					{#snippet child({ props })}
						<a href="/activity" {...props}>
							<ResultIcon result={a.result} class="mt-0.5" />
							<span class="min-w-0 flex-1">
								<span class="block truncate text-[13px] font-medium text-foreground">{a.resourceName}</span>
								<span class="line-clamp-2 block text-[12px] text-muted-foreground">{a.message}</span>
							</span>
							<span class="shrink-0 text-[11px] text-muted-foreground">{formatRelative(a.timestamp)}</span>
						</a>
					{/snippet}
				</DropdownMenu.Item>
			{/each}
		</div>
		<div class="border-t border-border p-1">
			<DropdownMenu.Item class="justify-center text-primary">
				{#snippet child({ props })}<a href="/activity" {...props}>View all activity</a>{/snippet}
			</DropdownMenu.Item>
		</div>
	</DropdownMenu.Content>
</DropdownMenu.Root>
