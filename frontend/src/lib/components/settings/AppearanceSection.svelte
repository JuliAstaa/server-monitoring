<script lang="ts">
	import { Monitor, Moon, Sun } from "@lucide/svelte";
	import { setMode, userPrefersMode } from "mode-watcher";
	import { cn } from "#lib/utils.js";
	import SettingsSection from "./SettingsSection.svelte";

	type Pref = "light" | "dark" | "system";
	const OPTIONS: { id: Pref; label: string; icon: typeof Sun }[] = [
		{ id: "light", label: "Light", icon: Sun },
		{ id: "dark", label: "Dark", icon: Moon },
		{ id: "system", label: "System", icon: Monitor },
	];
	const current = $derived(userPrefersMode.current as Pref);

	// Arrow keys move the selection, as in a native radio group.
	function onkeydown(e: KeyboardEvent, idx: number) {
		const step = e.key === "ArrowRight" || e.key === "ArrowDown" ? 1 : e.key === "ArrowLeft" || e.key === "ArrowUp" ? -1 : 0;
		if (!step) return;
		e.preventDefault();
		const next = OPTIONS[(idx + step + OPTIONS.length) % OPTIONS.length];
		setMode(next.id);
		document.getElementById(`theme-${next.id}`)?.focus();
	}
</script>

<SettingsSection title="Appearance" description="Saved in this browser only. Applies immediately.">
	<div class="py-5">
		<p class="text-[13px] font-medium" id="theme-label">Theme</p>
		<div role="radiogroup" aria-labelledby="theme-label" class="mt-3 grid max-w-xl grid-cols-3 gap-3">
			{#each OPTIONS as o, idx (o.id)}
				{@const active = current === o.id}
				<button
					id={`theme-${o.id}`}
					type="button"
					role="radio"
					aria-checked={active}
					tabindex={active ? 0 : -1}
					onclick={() => setMode(o.id)}
					onkeydown={(e) => onkeydown(e, idx)}
					class={cn(
						"cursor-pointer rounded-xl border p-2.5 text-left transition-colors focus-visible:ring-3 focus-visible:ring-ring/40 focus-visible:outline-none",
						active ? "border-primary ring-3 ring-primary/15" : "border-border hover:border-foreground/20"
					)}
				>
					<div
						class={cn(
							"mb-2.5 h-16 overflow-hidden rounded-lg border border-border",
							o.id === "dark"
								? "bg-[#0f1115]"
								: o.id === "light"
									? "bg-[#f5f6f8]"
									: "bg-[linear-gradient(90deg,#f5f6f8_50%,#0f1115_50%)]"
						)}
						aria-hidden="true"
					>
						<div class={cn("mt-2 ml-2 h-full rounded-tl-md", o.id === "dark" ? "bg-[#161920]" : "bg-white")}></div>
					</div>
					<span class="flex items-center gap-1.5 text-[13px] font-medium">
						<o.icon class="size-3.5 text-muted-foreground" aria-hidden="true" />
						{o.label}
					</span>
				</button>
			{/each}
		</div>
	</div>
</SettingsSection>
