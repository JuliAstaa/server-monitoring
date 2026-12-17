import type { AppSettings } from "#lib/api/types.js";

export type SettingsErrors = Partial<Record<keyof AppSettings["monitoring"] | "timeoutSec" | "webhookUrl", string>>;

const isInt = (v: unknown): v is number => typeof v === "number" && Number.isInteger(v);
const pct = (v: unknown) => (isInt(v) && v >= 1 && v <= 100 ? undefined : "Enter a whole number from 1 to 100.");

/** Client-side checks so obvious mistakes never reach the backend (which validates again). */
export function validateSettings(d: AppSettings): SettingsErrors {
	const m = d.monitoring;
	const e: SettingsErrors = {
		scrapeIntervalSec: isInt(m.scrapeIntervalSec) && m.scrapeIntervalSec >= 1 ? undefined : "Must be at least 1 second.",
		nodeExporterPort:
			isInt(m.nodeExporterPort) && m.nodeExporterPort >= 1 && m.nodeExporterPort <= 65535
				? undefined
				: "Enter a port from 1 to 65535.",
		retentionDays: isInt(m.retentionDays) && m.retentionDays >= 1 ? undefined : "Must be at least 1 day.",
		cpuWarnPct: pct(m.cpuWarnPct),
		memoryWarnPct: pct(m.memoryWarnPct),
		storageWarnPct: pct(m.storageWarnPct),
		storageCriticalPct:
			pct(m.storageCriticalPct) ??
			(m.storageCriticalPct > m.storageWarnPct ? undefined : "Must be higher than the warning threshold."),
		timeoutSec:
			isInt(d.connection.timeoutSec) && d.connection.timeoutSec >= 1 && d.connection.timeoutSec <= 60
				? undefined
				: "Enter 1 to 60 seconds.",
		webhookUrl:
			d.notifications.webhook && !/^https?:\/\/\S+$/.test(d.notifications.webhookUrl)
				? "Enter an http(s) URL."
				: undefined,
	};
	for (const k of Object.keys(e) as (keyof SettingsErrors)[]) if (!e[k]) delete e[k];
	return e;
}
