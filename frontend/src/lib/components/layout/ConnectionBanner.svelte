<script lang="ts">
	import { PlugZap, RefreshCw } from "@lucide/svelte";
	import { useQueryClient } from "@tanstack/svelte-query";
	import { Button } from "#lib/components/ui/button/index.js";
	import { createConnectionQuery } from "#lib/queries/index.js";
	import { cn } from "#lib/utils.js";

	const qc = useQueryClient();
	const connection = createConnectionQuery();
</script>

{#if connection.data?.status === "disconnected"}
	<div
		role="alert"
		class="flex flex-wrap items-center gap-3 border-b border-danger/20 bg-danger/[0.06] px-4 py-2.5 text-[13px] sm:px-6 lg:px-8"
	>
		<PlugZap class="size-4 text-danger" aria-hidden="true" />
		<span class="font-medium text-danger">Connection to Proxmox lost.</span>
		<span class="text-foreground/75">
			Live data is unavailable and management actions are disabled. {connection.data.message}
		</span>
		<Button
			size="sm"
			variant="secondary"
			class="ml-auto"
			disabled={connection.isFetching}
			onclick={() => {
				connection.refetch();
				qc.invalidateQueries();
			}}
		>
			<RefreshCw class={cn(connection.isFetching && "animate-spin")} /> Retry now
		</Button>
	</div>
{/if}
