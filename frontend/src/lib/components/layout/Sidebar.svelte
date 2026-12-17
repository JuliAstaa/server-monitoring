<script lang="ts">
	import { cn } from "#lib/utils.js";
	import * as Sheet from "#lib/components/ui/sheet/index.js";
	import SidebarContent from "./SidebarContent.svelte";

	interface Props {
		collapsed: boolean;
		onToggle: () => void;
		mobileOpen: boolean;
	}
	let { collapsed, onToggle, mobileOpen = $bindable() }: Props = $props();
</script>

<!-- Desktop (>= 1024px): sticky rail, 244px or 68px collapsed. -->
<aside
	class={cn(
		"sticky top-0 hidden h-screen shrink-0 border-r border-border bg-surface transition-[width] duration-200 lg:block",
		collapsed ? "w-[68px]" : "w-[244px]"
	)}
>
	<SidebarContent narrow={collapsed} {collapsed} {onToggle} />
</aside>

<!-- Below 1024px: off-canvas drawer (focus trapped by the Sheet dialog). -->
<Sheet.Root bind:open={mobileOpen}>
	<Sheet.Content side="left" showCloseButton={false} class="w-[264px] gap-0 border-r border-border bg-surface p-0 shadow-pop sm:max-w-[264px] lg:hidden">
		<Sheet.Title class="sr-only">Navigation</Sheet.Title>
		<SidebarContent narrow={false} isMobile onClose={() => (mobileOpen = false)} />
	</Sheet.Content>
</Sheet.Root>
