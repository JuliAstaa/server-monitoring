<script lang="ts">
	import { page } from "$app/state";
	import { ChevronRight } from "@lucide/svelte";
	import { PAGE_TITLES } from "#lib/nav.js";
	import { cn } from "#lib/utils.js";
	import { createInstancesQuery } from "#lib/queries/index.js";

	const instances = createInstancesQuery();

	// group › page › instance (or node) name
	const crumbs = $derived.by(() => {
		const parts = page.url.pathname.split("/").filter(Boolean);
		const title = PAGE_TITLES[parts[0] ?? ""] ?? { label: "Not found", group: "" };
		const list: Array<{ label: string; href?: string }> = [
			{ label: title.group },
			{ label: title.label, href: parts[1] ? `/${parts[0]}` : undefined },
		];
		if (parts[1]) {
			if (parts[0] === "vms" || parts[0] === "containers") {
				const type = parts[0] === "vms" ? "qemu" : "lxc";
				const inst = instances.data?.find((i) => String(i.vmid) === parts[1] && i.type === type);
				list.push({ label: inst ? inst.name : `#${parts[1]}` });
			} else {
				list.push({ label: decodeURIComponent(parts[1]) });
			}
		}
		return list.filter((c) => c.label);
	});
</script>

<nav aria-label="Breadcrumb" class="hidden min-w-0 items-center gap-1.5 text-[13px] md:flex">
	{#each crumbs as c, i (i)}
		{@const last = i === crumbs.length - 1}
		<span class="flex min-w-0 items-center gap-1.5">
			{#if i > 0}<ChevronRight class="size-3.5 shrink-0 text-muted-foreground/70" aria-hidden="true" />{/if}
			{#if c.href}
				<a href={c.href} class="truncate text-muted-foreground hover:text-foreground">{c.label}</a>
			{:else}
				<span
					class={cn("truncate", last ? "font-medium text-foreground" : "text-muted-foreground")}
					aria-current={last ? "page" : undefined}>{c.label}</span
				>
			{/if}
		</span>
	{/each}
</nav>
