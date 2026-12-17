import { MutationCache, QueryCache, QueryClient } from "@tanstack/svelte-query";
import { goto } from "$app/navigation";
import { ApiError } from "#lib/api/errors.js";

/** Codes where retrying cannot help: fail fast and show the error state. */
const NO_RETRY = new Set(["permission_denied", "not_found", "connection_failed", "timeout", "metrics_unavailable", "unauthenticated"]);

/** A session that ended (expired, signed out elsewhere) sends the user to sign in, once. */
function onError(error: unknown) {
	if (!(error instanceof ApiError) || error.code !== "unauthenticated") return;
	if (typeof window === "undefined" || window.location.pathname === "/login") return;
	const next = window.location.pathname + window.location.search;
	void goto(`/login?next=${encodeURIComponent(next)}`, { replace: true });
}

export function createAppQueryClient() {
	return new QueryClient({
		queryCache: new QueryCache({ onError }),
		mutationCache: new MutationCache({ onError }),
		defaultOptions: {
			queries: {
				refetchOnWindowFocus: false,
				staleTime: 5_000,
				retry: (failureCount, error) => {
					if (error instanceof ApiError && NO_RETRY.has(error.code)) return false;
					return failureCount < 1;
				},
			},
		},
	});
}
