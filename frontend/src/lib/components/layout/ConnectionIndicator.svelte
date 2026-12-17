<script lang="ts">
	import { FlaskConical } from "@lucide/svelte";
	import { useQueryClient } from "@tanstack/svelte-query";
	import * as DropdownMenu from "#lib/components/ui/dropdown-menu/index.js";
	import { Switch } from "#lib/components/ui/switch/index.js";
	import StatusDot from "#lib/components/common/StatusDot.svelte";
	import StatusLabel from "#lib/components/common/StatusLabel.svelte";
	import { connectionSpec } from "#lib/components/common/status.js";
	import { createConnectionQuery } from "#lib/queries/index.js";
	import { mock, SCENARIOS, type MockScenario } from "#lib/state/mock-controls.svelte.js";
	import { formatRelative } from "#lib/format.js";
	import { cn } from "#lib/utils.js";

	const qc = useQueryClient();
	const connection = createConnectionQuery();
	const data = $derived(connection.data);
	const spec = $derived(data ? connectionSpec(data.status) : null);
</script>

<DropdownMenu.Root>
	<DropdownMenu.Trigger
		class="flex h-9 cursor-pointer items-center gap-2 rounded-btn px-2.5 text-[13px] hover:bg-foreground/[0.04]"
		aria-label={spec ? `Proxmox connection: ${spec.label}` : "Proxmox connection"}
	>
		{#if connection.isLoading || !spec || !data}
			<StatusDot tone="unknown" />
		{:else}
			<StatusDot tone={spec.tone} pulse={data.status !== "healthy"} />
		{/if}
		<span class="hidden font-medium xl:inline">{spec?.label ?? "Checking…"}</span>
		{#if data?.status === "healthy" && data.latencyMs !== undefined}
			<span class="tabular hidden text-[12px] text-muted-foreground xl:inline">{data.latencyMs} ms</span>
		{/if}
	</DropdownMenu.Trigger>
	<DropdownMenu.Content align="end" class="w-[360px] max-w-[calc(100vw-16px)] p-0">
		<div class="border-b border-border p-3.5">
			<div class="flex items-center justify-between">
				<span class="text-[13px] font-medium">Proxmox connection</span>
				{#if spec}<StatusLabel {spec} />{/if}
			</div>
			{#if data}
				<dl class="mt-3 grid grid-cols-[auto_1fr] gap-x-4 gap-y-1.5 text-[12px]">
					<dt class="text-muted-foreground">Cluster</dt>
					<dd class="text-right font-medium">{data.clusterName}</dd>
					<dt class="text-muted-foreground">Endpoint</dt>
					<dd class="truncate text-right font-mono text-[11px]">{data.endpoint.replace("https://", "")}</dd>
					<dt class="text-muted-foreground">Latency</dt>
					<dd class="tabular text-right">{data.latencyMs !== undefined ? `${data.latencyMs} ms` : "–"}</dd>
					<dt class="text-muted-foreground">Last check</dt>
					<dd class="text-right">{formatRelative(data.lastCheckedAt)}</dd>
				</dl>
			{:else if connection.isError}
				<p class="mt-3 text-[12px] text-danger">{connection.error.message}</p>
			{/if}
			{#if data?.message}
				<p
					class={cn(
						"mt-3 rounded-md px-2.5 py-2 text-[12px]",
						data.status === "disconnected" ? "bg-danger/[0.07] text-danger" : "bg-warning/10"
					)}
				>
					{data.message}
				</p>
			{/if}
		</div>
		{#if mock.enabled}
			<div class="p-1">
				<DropdownMenu.Label class="flex items-center gap-1.5">
					<FlaskConical class="size-3.5" /> Prototype scenario
				</DropdownMenu.Label>
				<DropdownMenu.RadioGroup value={mock.scenario} onValueChange={(v) => mock.setScenario(v as MockScenario, qc)}>
					{#each SCENARIOS as s (s.id)}
						<DropdownMenu.RadioItem value={s.id}>
							<span class="flex-1 whitespace-nowrap">{s.label}</span>
							<span class="truncate text-[11px] text-muted-foreground">{s.hint}</span>
						</DropdownMenu.RadioItem>
					{/each}
				</DropdownMenu.RadioGroup>
				<DropdownMenu.Separator />
				<label
					class="flex cursor-pointer items-center justify-between gap-3 rounded-md px-2 py-1.5 text-[13px] hover:bg-foreground/[0.04]"
				>
					Fail next power actions
					<Switch checked={mock.failOperations} onCheckedChange={(v) => mock.setFailOperations(v)} />
				</label>
			</div>
		{/if}
	</DropdownMenu.Content>
</DropdownMenu.Root>
