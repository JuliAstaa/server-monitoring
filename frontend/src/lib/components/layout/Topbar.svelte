<script lang="ts">
	import { Menu, Search } from "@lucide/svelte";
	import { Button } from "#lib/components/ui/button/index.js";
	import Breadcrumbs from "./Breadcrumbs.svelte";
	import ConnectionIndicator from "./ConnectionIndicator.svelte";
	import Notifications from "./Notifications.svelte";
	import UserMenu from "./UserMenu.svelte";

	let { onOpenSearch, onOpenMobileNav }: { onOpenSearch: () => void; onOpenMobileNav: () => void } = $props();

	const isMac = typeof navigator !== "undefined" && /Mac|iPhone|iPad/.test(navigator.platform);
</script>

<header class="sticky top-0 z-30 flex h-14 shrink-0 items-center gap-3 border-b border-border bg-surface px-4 sm:px-6">
	<Button variant="ghost" size="icon-sm" class="lg:hidden" onclick={onOpenMobileNav} aria-label="Open menu">
		<Menu />
	</Button>
	<Breadcrumbs />

	<div class="ml-auto flex items-center gap-1.5 sm:gap-2">
		<button
			onclick={onOpenSearch}
			class="flex h-9 w-9 cursor-pointer items-center gap-2 rounded-input border border-border bg-surface px-2.5 text-[13px] text-muted-foreground shadow-soft hover:border-foreground/15 sm:w-64 md:w-72"
			aria-label="Search"
			aria-keyshortcuts={isMac ? "Meta+K" : "Control+K"}
		>
			<Search class="size-4 shrink-0" />
			<span class="hidden flex-1 truncate text-left sm:block">Search instances, nodes…</span>
			<kbd class="hidden rounded border border-border bg-surface-muted px-1.5 font-sans text-[11px] text-muted-foreground sm:block">
				{isMac ? "⌘K" : "Ctrl K"}
			</kbd>
		</button>
		<ConnectionIndicator />
		<Notifications />
		<UserMenu />
	</div>
</header>
