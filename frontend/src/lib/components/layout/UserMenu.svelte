<script lang="ts">
	import { goto } from "$app/navigation";
	import { LogOut, Settings, User } from "@lucide/svelte";
	import { createMutation, useQueryClient } from "@tanstack/svelte-query";
	import { api } from "#lib/api/client.js";
	import { createMeQuery } from "#lib/queries/index.js";
	import * as DropdownMenu from "#lib/components/ui/dropdown-menu/index.js";

	const qc = useQueryClient();
	const me = createMeQuery();

	const initials = $derived.by(() => {
		const name = me.data?.name ?? "";
		const parts = name.split(/[\s@._-]+/).filter(Boolean);
		return ((parts[0]?.[0] ?? "") + (parts[1]?.[0] ?? "")).toUpperCase() || "?";
	});

	const signOut = createMutation(() => ({
		mutationFn: () => api.logout(),
		onSettled: async () => {
			qc.clear();
			await goto("/login", { replace: true });
		},
	}));
</script>

<DropdownMenu.Root>
	<DropdownMenu.Trigger class="ml-0.5 flex cursor-pointer items-center gap-2 rounded-full" aria-label="Account menu">
		<span class="flex size-8 items-center justify-center rounded-full bg-primary/12 text-[12px] font-semibold text-primary">
			{initials}
		</span>
	</DropdownMenu.Trigger>
	<DropdownMenu.Content align="end" class="w-56">
		<div class="px-2 py-2">
			{#if me.data}
				<div class="truncate text-[13px] font-medium">{me.data.name}</div>
				<div class="truncate text-[12px] text-muted-foreground">{me.data.id} · {me.data.role}</div>
			{:else}
				<div class="text-[13px] text-muted-foreground">Loading account…</div>
			{/if}
		</div>
		<DropdownMenu.Separator />
		<DropdownMenu.Item disabled><User /> Profile</DropdownMenu.Item>
		<DropdownMenu.Item>
			{#snippet child({ props })}<a href="/settings" {...props}><Settings /> Settings</a>{/snippet}
		</DropdownMenu.Item>
		<DropdownMenu.Separator />
		<DropdownMenu.Item disabled={signOut.isPending} onSelect={() => signOut.mutate()}><LogOut /> Sign out</DropdownMenu.Item>
	</DropdownMenu.Content>
</DropdownMenu.Root>
