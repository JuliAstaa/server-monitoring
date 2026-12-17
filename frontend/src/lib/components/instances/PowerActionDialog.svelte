<script lang="ts">
	import { createMutation } from "@tanstack/svelte-query";
	import { FlaskConical, LoaderCircle, Play, Power, RotateCcw, Square, TriangleAlert } from "@lucide/svelte";
	import { api } from "#lib/api/client.js";
	import type { Instance, PowerAction, Task } from "#lib/api/types.js";
	import { Button } from "#lib/components/ui/button/index.js";
	import { Checkbox } from "#lib/components/ui/checkbox/index.js";
	import * as Dialog from "#lib/components/ui/dialog/index.js";
	import { Input } from "#lib/components/ui/input/index.js";
	import { errorCopy } from "#lib/components/common/error-copy.js";
	import { ACTION_LABEL, tasks } from "#lib/state/tasks.svelte.js";
	import { cn } from "#lib/utils.js";

	type Target = Pick<Instance, "vmid" | "name" | "type" | "node" | "tags">;

	/**
	 * Confirmation for a power action. Mount it only while open so each opening starts fresh.
	 * A rejected request keeps the dialog open with the error; success only means "task queued".
	 */
	interface Props {
		target: Target;
		action: PowerAction;
		onClose: () => void;
	}
	let { target, action, onClose }: Props = $props();

	const ICON = { start: Play, shutdown: Power, reboot: RotateCcw, stop: Square };

	let open = $state(true);
	let ack = $state(false);
	let typed = $state("");

	const mutation = createMutation(() => ({
		mutationFn: () =>
			api.performPowerAction({ type: target.type, vmid: target.vmid, node: target.node, action }),
		onSuccess: (task: Task) => {
			tasks.track(task);
			close();
		},
	}));

	const kind = $derived(target.type === "lxc" ? "container" : "virtual machine");
	const copy = $derived.by(() => {
		switch (action) {
			case "start":
				return {
					title: `Start ${target.name}?`,
					body: `The ${kind} will boot on ${target.node}. Resources are reserved as soon as it starts.`,
				};
			case "shutdown":
				return {
					title: `Shut down ${target.name}?`,
					body:
						target.type === "lxc"
							? "The container's init system is asked to stop services cleanly. This can take up to a minute."
							: "An ACPI shutdown signal is sent so the guest OS can stop services cleanly. This can take a few minutes.",
				};
			case "reboot":
				return {
					title: `Reboot ${target.name}?`,
					body: `Services on this ${kind} will be unavailable until it comes back up.`,
				};
			case "stop":
				return {
					title: `Force stop ${target.name}?`,
					body: `This immediately powers off the ${kind} on ${target.node}.`,
				};
		}
	});

	const Icon = $derived(ICON[action]);
	const isStop = $derived(action === "stop");
	const needsName = $derived(isStop && target.tags.includes("critical"));
	const canConfirm = $derived(
		!mutation.isPending && (!isStop || (ack && (!needsName || typed === target.name)))
	);
	const err = $derived(mutation.error ? errorCopy(mutation.error) : null);

	function close() {
		open = false;
	}

	function onOpenChange(next: boolean) {
		// Don't let the dialog be dismissed while the request is in flight.
		if (!next && mutation.isPending) {
			open = true;
			return;
		}
		open = next;
	}
</script>

<Dialog.Root bind:open {onOpenChange} onOpenChangeComplete={(o) => !o && onClose()}>
	<Dialog.Content class={cn("sm:max-w-[440px]", isStop && "sm:max-w-[460px]")} showCloseButton={false}>
		<Dialog.Header>
			<span
				class={cn(
					"mb-2 flex size-10 items-center justify-center rounded-xl",
					isStop ? "bg-danger/10 text-danger" : "bg-primary/10 text-primary"
				)}
			>
				<Icon class="size-5" aria-hidden="true" />
			</span>
			<Dialog.Title>{copy.title}</Dialog.Title>
			<Dialog.Description>{copy.body}</Dialog.Description>
		</Dialog.Header>

		<div class="rounded-lg border border-border bg-surface-muted px-3 py-2.5 text-[12px]">
			<span class="text-muted-foreground">{target.type === "lxc" ? "Container" : "VM"}</span>
			<span class="tabular font-medium">{target.vmid}</span>
			<span class="text-muted-foreground">· {target.name} · {target.node}</span>
		</div>

		{#if isStop}
			<div class="rounded-lg border border-danger/25 bg-danger/[0.05] p-3.5">
				<div class="flex gap-2.5">
					<TriangleAlert class="mt-0.5 size-4 shrink-0 text-danger" aria-hidden="true" />
					<div class="text-[13px]">
						<p class="font-medium text-danger">Workloads will be interrupted without a graceful shutdown.</p>
						<p class="mt-1 text-foreground/75">
							Like pulling the power cable: unsaved data can be lost and filesystems or databases may need
							recovery on next boot. Use <b>Shut down</b> if the guest is still responsive.
						</p>
					</div>
				</div>
				<label class="mt-3 flex cursor-pointer items-center gap-2.5 text-[13px]">
					<Checkbox bind:checked={ack} disabled={mutation.isPending} />
					I understand running workloads will be interrupted
				</label>
				{#if needsName}
					<div class="mt-3">
						<label class="text-[12px] text-foreground/75" for="confirm-name">
							This instance is tagged <b>critical</b>. Type
							<span class="font-mono font-medium">{target.name}</span> to confirm.
						</label>
						<Input
							id="confirm-name"
							class="mt-1.5 font-mono"
							bind:value={typed}
							autocomplete="off"
							spellcheck={false}
							disabled={mutation.isPending}
						/>
					</div>
				{/if}
			</div>
		{/if}

		{#if err}
			<div role="alert" class="rounded-lg border border-danger/25 bg-danger/[0.05] p-3 text-[13px]">
				<p class="font-medium text-danger">{err.title}</p>
				<p class="mt-0.5 font-mono text-[12px] break-words text-foreground/75">{err.message}</p>
			</div>
		{/if}

		{#if api.mode === "mock"}
			<p class="flex items-center gap-1.5 text-[12px] text-muted-foreground">
				<FlaskConical class="size-3.5" aria-hidden="true" />
				Prototype: this runs against mock data. No real server is affected.
			</p>
		{/if}

		<Dialog.Footer>
			<Button variant="secondary" onclick={close} disabled={mutation.isPending}>Cancel</Button>
			<Button variant={isStop ? "danger" : "default"} disabled={!canConfirm} onclick={() => mutation.mutate()}>
				{#if mutation.isPending}<LoaderCircle class="animate-spin" aria-hidden="true" />{/if}
				{mutation.isPending ? "Sending…" : isStop ? "Force stop" : ACTION_LABEL[action]}
			</Button>
		</Dialog.Footer>
	</Dialog.Content>
</Dialog.Root>
