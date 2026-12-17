<script lang="ts">
	import { TriangleAlert } from "@lucide/svelte";
	import type { StoragePool } from "#lib/api/types.js";
	import { Badge } from "#lib/components/ui/badge/index.js";
	import * as Table from "#lib/components/ui/table/index.js";
	import StatusLabel from "#lib/components/common/StatusLabel.svelte";
	import Tag from "#lib/components/common/Tag.svelte";
	import UsageBar from "#lib/components/common/UsageBar.svelte";
	import type { StatusSpec } from "#lib/components/common/status.js";
	import { formatBytes, formatPct } from "#lib/format.js";
	import { cn } from "#lib/utils.js";
	import { STORAGE_TYPE_LABEL } from "./storage.js";

	interface Props {
		rows: StoragePool[];
		warn: number;
		crit: number;
	}
	let { rows, warn, crit }: Props = $props();

	type Level = "off" | "crit" | "warn" | "ok";
	const levelOf = (p: StoragePool): Level => {
		if (p.status !== "available" || p.total <= 0) return "off";
		const r = p.used / p.total;
		return r >= crit ? "crit" : r >= warn ? "warn" : "ok";
	};
	const SPEC: Record<Level, StatusSpec> = {
		off: { tone: "danger", label: "Unavailable", marker: "crit" },
		crit: { tone: "danger", label: "Critical", marker: "crit" },
		warn: { tone: "warning", label: "Warning", marker: "warn" },
		ok: { tone: "success", label: "Available", marker: "dot" },
	};
</script>

<Table.Root>
	<Table.Header>
		<Table.Row>
			<Table.Head>Storage</Table.Head>
			<Table.Head>Node</Table.Head>
			<Table.Head>Type</Table.Head>
			<Table.Head class="text-right">Total</Table.Head>
			<Table.Head class="text-right">Used</Table.Head>
			<Table.Head class="text-right">Available</Table.Head>
			<Table.Head class="w-[220px]" aria-sort="descending">Usage</Table.Head>
			<Table.Head>Status</Table.Head>
		</Table.Row>
	</Table.Header>
	<Table.Body>
		{#each rows as p (`${p.node}-${p.id}`)}
			{@const level = levelOf(p)}
			{@const up = level !== "off"}
			{@const r = up ? p.used / p.total : 0}
			<Table.Row class={cn(level === "crit" && "bg-danger/[0.03]")}>
				<Table.Cell>
					<div class="font-medium">{p.id}</div>
					<div class="mt-0.5 flex flex-wrap gap-1">
						{#each p.content as c (c)}<Tag>{c}</Tag>{/each}
					</div>
				</Table.Cell>
				<Table.Cell>
					{#if p.shared}<Badge variant="primary">Shared</Badge>{:else}<span class="text-foreground/80">{p.node}</span>{/if}
				</Table.Cell>
				<Table.Cell class="text-foreground/80">{STORAGE_TYPE_LABEL[p.type] ?? p.type}</Table.Cell>
				<Table.Cell class="tabular text-right">{formatBytes(p.total)}</Table.Cell>
				<Table.Cell class="tabular text-right">{up ? formatBytes(p.used) : "–"}</Table.Cell>
				<Table.Cell class="tabular text-right">{up ? formatBytes(p.available) : "–"}</Table.Cell>
				<Table.Cell>
					{#if up}
						<div class="flex items-center gap-2.5">
							<UsageBar value={r} {warn} {crit} size="md" label={`${p.id} usage`} class="flex-1" />
							<span
								class={cn(
									"tabular w-11 shrink-0 text-right text-[13px]",
									level === "crit" && "font-medium text-danger",
									level === "warn" && "font-medium"
								)}
							>
								{formatPct(r)}
							</span>
							{#if level === "crit" || level === "warn"}
								<TriangleAlert
									aria-label={level === "crit" ? "Critical usage" : "High usage"}
									class={cn("size-4 shrink-0", level === "crit" ? "text-danger" : "text-warning")}
								/>
							{:else}
								<span class="size-4 shrink-0" aria-hidden="true"></span>
							{/if}
						</div>
					{:else}
						<span class="text-[13px] text-muted-foreground">–</span>
					{/if}
				</Table.Cell>
				<Table.Cell><StatusLabel spec={SPEC[level]} /></Table.Cell>
			</Table.Row>
		{/each}
	</Table.Body>
</Table.Root>
