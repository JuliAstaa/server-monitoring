<script lang="ts">
	import { page } from "$app/state";
	import { PanelLeftClose, PanelLeftOpen, X } from "@lucide/svelte";
	import { NAV, isActivePath } from "#lib/nav.js";
	import { cn } from "#lib/utils.js";
	import { createSettingsQuery, createSummaryQuery } from "#lib/queries/index.js";
	import * as Tooltip from "#lib/components/ui/tooltip/index.js";
	import StatusDot from "#lib/components/common/StatusDot.svelte";
	import Logo from "./Logo.svelte";

	interface Props {
		/** Icons only (desktop collapsed). */
		narrow: boolean;
		/** Rendered inside the off-canvas drawer. */
		isMobile?: boolean;
		collapsed?: boolean;
		onToggle?: () => void;
		onClose?: () => void;
	}
	let { narrow, isMobile = false, collapsed = false, onToggle, onClose }: Props = $props();

	const summary = createSummaryQuery();
	const settings = createSettingsQuery();
	// Settings › General › Display name, with the product name as fallback.
	const appName = $derived(settings.data?.general.displayName.trim() || "Calm Infrastructure");
	const counts = $derived(
		summary.data
			? { vms: summary.data.vms.total, lxc: summary.data.lxc.total, nodes: summary.data.nodes.total }
			: undefined
	);
</script>

<div class="flex h-full flex-col">
	<div class={cn("flex h-14 shrink-0 items-center gap-2.5 border-b border-border", narrow ? "justify-center px-0" : "px-4")}>
		<Logo class="size-7 shrink-0" />
		{#if !narrow}
			<div class="min-w-0 flex-1 leading-tight">
				<div class="truncate text-[13px] font-semibold">{appName}</div>
				<div class="truncate text-[11px] text-muted-foreground">{summary.data?.clusterName ?? "Proxmox VE"}</div>
			</div>
		{/if}
		{#if isMobile}
			<button
				onclick={onClose}
				class="cursor-pointer rounded-md p-1.5 text-muted-foreground hover:bg-foreground/[0.05]"
				aria-label="Close menu"
			>
				<X class="size-4" />
			</button>
		{/if}
	</div>

	<nav class="scrollbar-thin flex-1 overflow-y-auto px-3 py-4" aria-label="Main">
		{#each NAV as section (section.group)}
			<div class="mb-5">
				{#if narrow}
					<div class="mx-auto mb-2 h-px w-6 bg-border"></div>
				{:else}
					<div class="mb-1.5 px-2 text-[11px] font-medium tracking-[0.06em] text-muted-foreground uppercase">
						{section.group}
					</div>
				{/if}
				<ul class="flex flex-col gap-0.5">
					{#each section.items as item (item.to)}
						{@const active = isActivePath(page.url.pathname, item.to)}
						{@const count = item.countKey && counts ? counts[item.countKey] : undefined}
						{#snippet link(props: Record<string, unknown> = {})}
							<a
								{...props}
								href={item.to}
								onclick={isMobile ? onClose : undefined}
								aria-current={active ? "page" : undefined}
								aria-label={narrow ? item.label : undefined}
								class={cn(
									"group relative flex h-9 items-center gap-2.5 rounded-lg text-[13px] transition-colors",
									narrow ? "justify-center" : "px-2.5",
									active
										? "bg-primary/[0.09] font-medium text-primary"
										: "text-foreground/75 hover:bg-foreground/[0.04] hover:text-foreground"
								)}
							>
								{#if active && !narrow}
									<span class="absolute top-2 bottom-2 -left-3 w-[3px] rounded-r-full bg-primary" aria-hidden="true"></span>
								{/if}
								<item.icon
									class={cn("size-[18px] shrink-0", active ? "text-primary" : "text-muted-foreground group-hover:text-foreground/80")}
									strokeWidth={1.8}
								/>
								{#if !narrow}
									<span class="flex-1 truncate">{item.label}</span>
									{#if count !== undefined}
										<span class="tabular text-[12px] text-muted-foreground">{count}</span>
									{/if}
								{/if}
							</a>
						{/snippet}
						<li>
							{#if narrow}
								<Tooltip.Root>
									<Tooltip.Trigger>
										{#snippet child({ props })}{@render link(props)}{/snippet}
									</Tooltip.Trigger>
									<Tooltip.Content side="right">{item.label}</Tooltip.Content>
								</Tooltip.Root>
							{:else}
								{@render link()}
							{/if}
						</li>
					{/each}
				</ul>
			</div>
		{/each}
	</nav>

	{#if !isMobile || (!narrow && summary.data)}
	<div class="shrink-0 border-t border-border p-3">
		{#if !narrow && summary.data}
			<div class="mb-2 rounded-lg bg-surface-muted px-3 py-2.5">
				<div class="flex items-center gap-2 text-[12px] font-medium">
					<StatusDot tone={summary.data.nodes.online === summary.data.nodes.total ? "success" : "warning"} />
					{summary.data.nodes.online} of {summary.data.nodes.total} nodes online
				</div>
				<div class="mt-0.5 text-[11px] text-muted-foreground">{summary.data.running} instances running</div>
			</div>
		{/if}
		{#if !isMobile}
			<button
				onclick={onToggle}
				class={cn(
					"flex h-8 w-full cursor-pointer items-center gap-2 rounded-lg text-[12px] text-muted-foreground hover:bg-foreground/[0.04] hover:text-foreground",
					narrow ? "justify-center" : "px-2.5"
				)}
				aria-label={collapsed ? "Expand sidebar" : "Collapse sidebar"}
				aria-expanded={!collapsed}
			>
				{#if collapsed}<PanelLeftOpen class="size-4" />{:else}<PanelLeftClose class="size-4" />{/if}
				{#if !narrow}Collapse{/if}
			</button>
		{/if}
	</div>
	{/if}
</div>
