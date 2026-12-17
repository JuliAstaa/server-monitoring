<script lang="ts">
	import type { Snippet } from "svelte";
	import { afterNavigate } from "$app/navigation";
	import Sidebar from "./Sidebar.svelte";
	import Topbar from "./Topbar.svelte";
	import CommandSearch from "./CommandSearch.svelte";
	import ConnectionBanner from "./ConnectionBanner.svelte";
	import ScenarioBanner from "./ScenarioBanner.svelte";

	let { children }: { children: Snippet } = $props();

	const SIDEBAR_KEY = "calm-sidebar-collapsed";

	function readCollapsed(): boolean {
		try {
			// Auto-collapse on mid-size screens (below 1280px) to leave room for tables.
			if (window.matchMedia("(max-width: 1279px)").matches) return true;
			return localStorage.getItem(SIDEBAR_KEY) === "1";
		} catch {
			return false;
		}
	}

	let collapsed = $state(readCollapsed());
	let mobileOpen = $state(false);
	let searchOpen = $state(false);

	function toggleSidebar() {
		collapsed = !collapsed;
		try {
			localStorage.setItem(SIDEBAR_KEY, collapsed ? "1" : "0");
		} catch {
			/* storage unavailable */
		}
	}

	function onKeydown(e: KeyboardEvent) {
		if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "k") {
			e.preventDefault();
			searchOpen = !searchOpen;
		}
	}

	afterNavigate(() => {
		mobileOpen = false;
	});
</script>

<svelte:window onkeydown={onKeydown} />

<div class="flex min-h-screen bg-background">
	<Sidebar {collapsed} onToggle={toggleSidebar} bind:mobileOpen />
	<div class="flex min-w-0 flex-1 flex-col">
		<Topbar onOpenSearch={() => (searchOpen = true)} onOpenMobileNav={() => (mobileOpen = true)} />
		<ScenarioBanner />
		<ConnectionBanner />
		<main class="mx-auto w-full max-w-[1600px] flex-1 px-4 py-6 sm:px-6 lg:px-8 lg:py-7">
			{@render children()}
		</main>
	</div>
	<CommandSearch bind:open={searchOpen} />
</div>
