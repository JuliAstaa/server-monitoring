import { Activity, CircleAlert, Clock, Lock, LogIn, PlugZap, SearchX, ServerCrash, TriangleAlert } from "@lucide/svelte";
import type { LucideIcon } from "@lucide/svelte";
import { ApiError, toApiError, type ApiErrorCode } from "#lib/api/errors.js";

/** The one place that maps API error codes to user-facing copy (CLAUDE.md section 8). */
const ERROR_COPY: Record<ApiErrorCode, { icon: LucideIcon; title: string; hint: string }> = {
	connection_failed: { icon: PlugZap, title: "Can't reach Proxmox", hint: "Check that the API endpoint is reachable and the node is online." },
	timeout: { icon: Clock, title: "The request timed out", hint: "The Proxmox API is slow to respond. It may be under heavy load." },
	permission_denied: { icon: Lock, title: "Permission denied", hint: "Your account role, or the Proxmox API token, lacks the privileges needed for this." },
	not_found: { icon: SearchX, title: "Not found", hint: "This resource may have been removed or moved to another node." },
	metrics_unavailable: { icon: Activity, title: "Metrics unavailable", hint: "Live status still works. Historical charts need Prometheus." },
	operation_failed: { icon: ServerCrash, title: "Operation failed", hint: "Proxmox reported an error for this task." },
	invalid_request: { icon: CircleAlert, title: "Invalid request", hint: "The request had a value the server could not accept." },
	unauthenticated: { icon: LogIn, title: "Signed out", hint: "Your session ended. Sign in again to continue." },
	unknown: { icon: TriangleAlert, title: "Something went wrong", hint: "An unexpected error occurred." },
};

/** Codes shown in warning tone rather than danger: the rest of the app still works. */
export const WARNING_CODES: ReadonlySet<ApiErrorCode> = new Set(["metrics_unavailable", "timeout"]);

export function errorCopy(err: unknown) {
	const e = toApiError(err);
	return { ...ERROR_COPY[e.code], message: e.message, code: e.code };
}

export function isApiError(e: unknown, code: ApiErrorCode) {
	return e instanceof ApiError && e.code === code;
}
