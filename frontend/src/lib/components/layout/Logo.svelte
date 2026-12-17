<script lang="ts">
	let { class: className = "size-8" }: { class?: string } = $props();
</script>

<svg viewBox="0 0 32 32" class={className} aria-hidden="true">
	<rect width="32" height="32" rx="9" fill="var(--primary)" />
	<rect x="8" y="9" width="16" height="3.2" rx="1.6" fill="#fff" opacity="0.95" />
	<rect x="8" y="14.4" width="11" height="3.2" rx="1.6" fill="#fff" opacity="0.75" />
	<rect x="8" y="19.8" width="14" height="3.2" rx="1.6" fill="#fff" opacity="0.55" />
	<circle cx="23" cy="16" r="1.9" fill="#fff" />
</svg>
