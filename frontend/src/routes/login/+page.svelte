<script lang="ts">
	import { goto } from "$app/navigation";
	import { page } from "$app/state";
	import { LoaderCircle } from "@lucide/svelte";
	import { createMutation, useQueryClient } from "@tanstack/svelte-query";
	import { api } from "#lib/api/client.js";
	import { toApiError } from "#lib/api/errors.js";
	import { qk } from "#lib/queries/keys.js";
	import { Button } from "#lib/components/ui/button/index.js";
	import { Input } from "#lib/components/ui/input/index.js";
	import Logo from "#lib/components/layout/Logo.svelte";

	const qc = useQueryClient();
	let username = $state("");
	let password = $state("");

	// Only same-site paths: never bounce to another origin after sign-in.
	const next = $derived.by(() => {
		const n = page.url.searchParams.get("next") ?? "/";
		return n.startsWith("/") && !n.startsWith("//") && !n.startsWith("/login") ? n : "/";
	});

	const signIn = createMutation(() => ({
		mutationFn: () => api.login({ username: username.trim(), password }),
		onSuccess: async (me) => {
			password = "";
			// Data cached for the previous user (or a signed-out shell) must not leak into this session.
			qc.clear();
			qc.setQueryData(qk.me, me);
			await goto(next, { replace: true });
		},
	}));

	const error = $derived(signIn.error ? toApiError(signIn.error) : null);

	function submit(e: SubmitEvent) {
		e.preventDefault();
		if (!username.trim() || !password || signIn.isPending) return;
		signIn.mutate();
	}
</script>

<svelte:head><title>Sign in · Calm Infrastructure</title></svelte:head>

<main class="flex min-h-dvh items-center justify-center bg-background px-4 py-10">
	<div class="w-full max-w-[380px]">
		<div class="mb-6 flex items-center gap-2.5">
			<Logo class="size-8" />
			<span class="text-[15px] font-semibold">Calm Infrastructure</span>
		</div>
		<form
			class="rounded-[14px] border border-border bg-card p-6 shadow-[0_1px_2px_rgb(16_24_40/.04),0_1px_3px_rgb(16_24_40/.03)]"
			onsubmit={submit}
			novalidate
		>
			<h1 class="text-[20px] font-semibold">Sign in</h1>
			<p class="mt-1 text-[13px] text-muted-foreground">Use the account your administrator created for you.</p>

			<div class="mt-5 grid gap-1.5">
				<label for="username" class="text-[13px] font-medium">Username</label>
				<Input
					id="username"
					name="username"
					autocomplete="username"
					autocapitalize="none"
					spellcheck={false}
					placeholder="name@pve"
					bind:value={username}
					required
				/>
			</div>
			<div class="mt-4 grid gap-1.5">
				<label for="password" class="text-[13px] font-medium">Password</label>
				<Input id="password" name="password" type="password" autocomplete="current-password" bind:value={password} required />
			</div>

			{#if error}
				<p class="mt-4 rounded-lg bg-danger/8 px-3 py-2 text-[13px] text-danger" role="alert">{error.message}</p>
			{/if}

			<Button type="submit" class="mt-5 w-full" disabled={!username.trim() || !password || signIn.isPending}>
				{#if signIn.isPending}<LoaderCircle class="animate-spin" aria-hidden="true" />{/if}
				Sign in
			</Button>
			{#if api.mode === "mock"}
				<p class="mt-4 text-[12px] text-muted-foreground">Prototype: any username and password sign you in as the demo administrator.</p>
			{/if}
		</form>
	</div>
</main>
