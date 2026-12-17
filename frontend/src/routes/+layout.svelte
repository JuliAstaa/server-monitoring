<script lang="ts">
	import "../app.css";
	import { QueryClientProvider } from "@tanstack/svelte-query";
	import { ModeWatcher } from "mode-watcher";
	import * as Tooltip from "#lib/components/ui/tooltip/index.js";
	import AppShell from "#lib/components/layout/AppShell.svelte";
	import TaskToasts from "#lib/components/instances/TaskToasts.svelte";
	import { createAppQueryClient } from "#lib/queries/client.js";
	import { page } from "$app/state";
	import type { LayoutProps } from "./$types";

	let { children }: LayoutProps = $props();

	const queryClient = createAppQueryClient();
</script>

<!-- Light by default like the prototype; Settings › Appearance switches light / dark / system. -->
<ModeWatcher defaultMode="light" />
<QueryClientProvider client={queryClient}>
	<Tooltip.Provider delayDuration={250}>
		{#if page.url.pathname === "/login"}
			<!-- Signed out: no shell, so nothing behind the form polls the API. -->
			{@render children()}
		{:else}
			<AppShell>
				{@render children()}
			</AppShell>
			<TaskToasts />
		{/if}
	</Tooltip.Provider>
</QueryClientProvider>
