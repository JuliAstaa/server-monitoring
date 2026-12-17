<script lang="ts">
	import PageTitle from "#lib/components/common/PageTitle.svelte";
	import { page } from "$app/state";
	import { Compass } from "@lucide/svelte";
	import * as Card from "#lib/components/ui/card/index.js";
	import { Button } from "#lib/components/ui/button/index.js";
	import EmptyState from "#lib/components/common/EmptyState.svelte";
</script>

<PageTitle title={page.status === 404 ? "Page not found" : "Error"} />

<Card.Root>
	<EmptyState
		icon={Compass}
		title={page.status === 404 ? "Page not found" : "Something went wrong"}
		description={page.status === 404 ? "The page you're looking for doesn't exist." : page.error?.message}
	>
		{#snippet action()}<Button size="sm" href="/">Go to overview</Button>{/snippet}
	</EmptyState>
</Card.Root>
