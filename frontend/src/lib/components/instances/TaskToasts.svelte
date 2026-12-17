<script lang="ts">
	import { useQueryClient } from "@tanstack/svelte-query";
	import { CircleCheck, CircleX, LoaderCircle, X } from "@lucide/svelte";
	import type { Task } from "#lib/api/types.js";
	import { ACTION_ING, ACTION_LABEL, isTerminal, tasks } from "#lib/state/tasks.svelte.js";
	import { cn } from "#lib/utils.js";

	/** Bottom-right toast stack for power-action tasks. Also owns task polling while mounted. */
	const qc = useQueryClient();

	$effect(() => {
		if (!tasks.hasOpen) return;
		return tasks.startPolling(qc);
	});

	const fmtTime = (iso?: string) =>
		iso
			? new Date(iso).toLocaleTimeString(undefined, {
					hour: "2-digit",
					minute: "2-digit",
					second: "2-digit",
					hour12: false,
				})
			: "";

	const heading = (t: Task) =>
		t.status === "success"
			? `${ACTION_LABEL[t.action]} completed`
			: t.status === "failed"
				? `${ACTION_LABEL[t.action]} failed`
				: `${ACTION_ING[t.action]} ${t.target.name}`;
</script>

<!-- z-40: above the page and topbar (z-30), below menus, dialogs and drawers (z-50) so it never blocks them. -->
<div
	aria-live="polite"
	aria-label="Task notifications"
	class="pointer-events-none fixed right-4 bottom-4 z-40 flex w-[min(360px,calc(100vw-32px))] flex-col gap-2"
>
	{#each tasks.visible as t (t.id)}
		{@const done = isTerminal(t)}
		<div
			class="pointer-events-auto animate-fade-in overflow-hidden rounded-xl border border-border bg-surface shadow-pop"
			role={t.status === "failed" ? "alert" : "status"}
		>
			<div class="flex items-start gap-3 p-3.5">
				<span
					class={cn(
						"mt-0.5 flex size-6 shrink-0 items-center justify-center rounded-full",
						t.status === "success"
							? "bg-success/10 text-success"
							: t.status === "failed"
								? "bg-danger/10 text-danger"
								: "bg-primary/10 text-primary"
					)}
				>
					{#if t.status === "success"}
						<CircleCheck class="size-4" aria-hidden="true" />
					{:else if t.status === "failed"}
						<CircleX class="size-4" aria-hidden="true" />
					{:else}
						<LoaderCircle class="size-4 animate-spin" aria-hidden="true" />
					{/if}
				</span>
				<div class="min-w-0 flex-1">
					<p class="text-[13px] font-medium">{heading(t)}</p>
					<p class="mt-0.5 truncate text-[12px] text-muted-foreground">
						{t.target.type === "lxc" ? "CT" : "VM"}
						{t.target.vmid} · {t.target.name} · {t.target.node}
					</p>
					<p
						class={cn(
							"mt-1.5 text-[12px]",
							t.status === "failed" ? "font-mono break-words whitespace-pre-line text-danger" : "text-foreground/75"
						)}
					>
						{#if t.status === "pending"}
							Pending: task queued on the node.
						{:else if t.status === "running"}
							Running: waiting for Proxmox to confirm.
						{:else if t.status === "success"}
							Confirmed by Proxmox at {fmtTime(t.finishedAt)}.
						{:else}
							{t.error ?? "The task failed without an error message."}
						{/if}
					</p>
				</div>
				{#if done}
					<button
						type="button"
						onclick={() => tasks.dismiss(t.id)}
						class="cursor-pointer rounded-md p-1 text-muted-foreground hover:bg-foreground/[0.05] hover:text-foreground"
						aria-label="Dismiss"
					>
						<X class="size-3.5" aria-hidden="true" />
					</button>
				{/if}
			</div>
			{#if !done}
				<div class="h-0.5 w-full overflow-hidden bg-primary/10" aria-hidden="true">
					<div
						class={cn(
							"h-full bg-primary transition-all duration-700",
							t.status === "pending" ? "w-1/4" : "w-2/3"
						)}
					></div>
				</div>
			{/if}
		</div>
	{/each}
</div>
