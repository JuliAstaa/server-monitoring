import type { ActivityResult, ConnectionStatus, HealthLevel, InstanceStatus, NodeStatus, TaskStatus } from "#lib/api/types.js";

export type Tone = "success" | "danger" | "warning" | "unknown" | "info" | "neutral";

export interface StatusSpec {
	tone: Tone;
	label: string;
	/** Shape carries meaning too, so status never relies on color alone. */
	marker: "dot" | "ring" | "warn" | "crit" | "unknown" | "spin" | "ok" | "info";
}

export const TONE_TEXT: Record<Tone, string> = {
	success: "text-success",
	danger: "text-danger",
	warning: "text-[color-mix(in_srgb,var(--warning)_80%,var(--foreground))]",
	unknown: "text-muted-foreground",
	info: "text-primary",
	neutral: "text-foreground/70",
};

export const TONE_BG: Record<Tone, string> = {
	success: "bg-success",
	danger: "bg-danger",
	warning: "bg-warning",
	unknown: "bg-unknown",
	info: "bg-primary",
	neutral: "bg-foreground/40",
};

export const instanceStatusSpec = (s: InstanceStatus): StatusSpec =>
	({
		running: { tone: "success", label: "Running", marker: "dot" },
		stopped: { tone: "neutral", label: "Stopped", marker: "ring" },
		paused: { tone: "warning", label: "Paused", marker: "warn" },
		unknown: { tone: "unknown", label: "Unknown", marker: "unknown" },
	})[s] as StatusSpec;

export const nodeStatusSpec = (s: NodeStatus): StatusSpec =>
	({
		online: { tone: "success", label: "Online", marker: "dot" },
		offline: { tone: "danger", label: "Offline", marker: "crit" },
		unknown: { tone: "unknown", label: "Unknown", marker: "unknown" },
	})[s] as StatusSpec;

export const resultSpec = (r: ActivityResult): StatusSpec =>
	({
		success: { tone: "success", label: "Success", marker: "ok" },
		failed: { tone: "danger", label: "Failed", marker: "crit" },
		warning: { tone: "warning", label: "Warning", marker: "warn" },
		info: { tone: "info", label: "Info", marker: "info" },
	})[r] as StatusSpec;

export const taskSpec = (s: TaskStatus): StatusSpec =>
	({
		pending: { tone: "neutral", label: "Pending", marker: "spin" },
		running: { tone: "info", label: "Running", marker: "spin" },
		success: { tone: "success", label: "Completed", marker: "ok" },
		failed: { tone: "danger", label: "Failed", marker: "crit" },
	})[s] as StatusSpec;

export const healthSpec = (h: HealthLevel): StatusSpec =>
	({
		healthy: { tone: "success", label: "Healthy", marker: "ok" },
		warning: { tone: "warning", label: "Warning", marker: "warn" },
		critical: { tone: "danger", label: "Degraded", marker: "crit" },
		unknown: { tone: "unknown", label: "Unknown", marker: "unknown" },
	})[h] as StatusSpec;

export const connectionSpec = (c: ConnectionStatus): StatusSpec =>
	({
		healthy: { tone: "success", label: "Connected", marker: "dot" },
		error: { tone: "warning", label: "Errors", marker: "warn" },
		disconnected: { tone: "danger", label: "Disconnected", marker: "crit" },
	})[c] as StatusSpec;
