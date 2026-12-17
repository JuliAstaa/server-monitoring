<script lang="ts">
	import * as Card from "#lib/components/ui/card/index.js";
	import { Skeleton } from "#lib/components/ui/skeleton/index.js";
</script>

<Card.Root class="flex flex-col gap-3 p-4" aria-busy="true">
	<div class="flex items-center justify-between">
		<Skeleton class="h-3.5 w-24" />
		<Skeleton class="size-7 rounded-lg" />
	</div>
	<Skeleton class="h-8 w-16" />
	<Skeleton class="h-3 w-28" />
</Card.Root>
