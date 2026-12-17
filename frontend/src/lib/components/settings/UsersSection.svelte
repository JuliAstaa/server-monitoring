<script lang="ts">
	import { UserPlus } from "@lucide/svelte";
	import { Badge } from "#lib/components/ui/badge/index.js";
	import { Button } from "#lib/components/ui/button/index.js";
	import * as Table from "#lib/components/ui/table/index.js";
	import * as Tooltip from "#lib/components/ui/tooltip/index.js";
	import EmptyState from "#lib/components/common/EmptyState.svelte";
	import ErrorState from "#lib/components/common/ErrorState.svelte";
	import StatusLabel from "#lib/components/common/StatusLabel.svelte";
	import TableSkeleton from "#lib/components/common/TableSkeleton.svelte";
	import { formatRelative } from "#lib/format.js";
	import { createUsersQuery } from "#lib/queries/index.js";
	import { clock } from "#lib/state/clock.svelte.js";
	import SettingsSection from "./SettingsSection.svelte";

	const q = createUsersQuery();
	const initials = (name: string) =>
		name
			.split(/\s+/)
			.map((p) => p[0])
			.slice(0, 2)
			.join("")
			.toUpperCase();
</script>

{#snippet invite()}
	<Tooltip.Root>
		<Tooltip.Trigger>
			{#snippet child({ props })}
				<Button {...props} aria-disabled="true" class="cursor-not-allowed opacity-50" onclick={(e: MouseEvent) => e.preventDefault()}>
					<UserPlus aria-hidden="true" /> Invite user<span class="sr-only">, not available: add users on the server with calm-backend user add</span>
				</Button>
			{/snippet}
		</Tooltip.Trigger>
		<Tooltip.Content>Add users on the server: <code class="font-mono">calm-backend user add name@pve</code></Tooltip.Content>
	</Tooltip.Root>
{/snippet}

<SettingsSection
	title="User management"
	description="People and automation accounts that can access this dashboard."
	action={invite}
>
	<div class="-mx-6">
		{#if q.isLoading}
			<TableSkeleton rows={5} cols={5} />
		{:else if q.error && !q.data}
			<ErrorState error={q.error} onRetry={() => q.refetch()} />
		{:else if !q.data?.length}
			<EmptyState title="No users" description="Accounts with access to this dashboard will appear here." compact />
		{:else}
			<Table.Root>
				<Table.Header>
					<Table.Row>
						<Table.Head class="pl-6">User</Table.Head>
						<Table.Head>Realm</Table.Head>
						<Table.Head>Role</Table.Head>
						<Table.Head>Status</Table.Head>
						<Table.Head>Last login</Table.Head>
					</Table.Row>
				</Table.Header>
				<Table.Body>
					{#each q.data as u (u.id)}
						<Table.Row>
							<Table.Cell class="pl-6">
								<div class="flex items-center gap-2.5">
									<span
										class="flex size-8 shrink-0 items-center justify-center rounded-full bg-foreground/[0.06] text-[11px] font-semibold text-foreground/70"
										aria-hidden="true"
									>
										{initials(u.name)}
									</span>
									<div class="min-w-0">
										<div class="font-medium">{u.name}</div>
										<div class="truncate text-[12px] text-muted-foreground">{u.email}</div>
									</div>
								</div>
							</Table.Cell>
							<Table.Cell class="font-mono text-[12px] text-foreground/80">{u.realm}</Table.Cell>
							<Table.Cell>
								<Badge variant={u.role === "Administrator" ? "primary" : "neutral"}>{u.role}</Badge>
							</Table.Cell>
							<Table.Cell>
								<StatusLabel
									spec={u.enabled
										? { tone: "success", label: "Active", marker: "dot" }
										: { tone: "neutral", label: "Disabled", marker: "ring" }}
								/>
							</Table.Cell>
							<Table.Cell class="text-foreground/80">
								{u.lastLogin ? formatRelative(u.lastLogin, clock.now) : "Never"}
							</Table.Cell>
						</Table.Row>
					{/each}
				</Table.Body>
			</Table.Root>
		{/if}
	</div>
</SettingsSection>
