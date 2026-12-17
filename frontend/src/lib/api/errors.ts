export type ApiErrorCode =
  | "connection_failed"
  | "timeout"
  | "permission_denied"
  | "not_found"
  | "metrics_unavailable"
  | "operation_failed"
  | "invalid_request"
  | "unauthenticated"
  | "unknown";

/** Normalized error every adapter throws, so the UI can render consistent error states. */
export class ApiError extends Error {
  readonly code: ApiErrorCode;
  readonly status?: number;
  constructor(code: ApiErrorCode, message: string, status?: number) {
    super(message);
    this.name = "ApiError";
    this.code = code;
    this.status = status;
  }
}

export function toApiError(err: unknown): ApiError {
  if (err instanceof ApiError) return err;
  if (err instanceof DOMException && err.name === "AbortError") return new ApiError("timeout", "The request timed out.");
  if (err instanceof TypeError) return new ApiError("connection_failed", "Could not reach the API server.");
  return new ApiError("unknown", err instanceof Error ? err.message : "Unexpected error");
}
