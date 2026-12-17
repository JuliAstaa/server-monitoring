/** Default thresholds (CLAUDE.md section 9); pages pass settings values when they have them. */
export const WARN_RATIO = 0.85;
export const CRIT_RATIO = 0.95;

export type UsageTone = "normal" | "warning" | "danger";

export function usageTone(r: number, warn = WARN_RATIO, crit = CRIT_RATIO): UsageTone {
	return r >= crit ? "danger" : r >= warn ? "warning" : "normal";
}

/** Storage thresholds from settings (percent) as ratios, falling back to the defaults. */
export function storageThresholds(m?: { storageWarnPct: number; storageCriticalPct: number }) {
	return {
		warn: (m?.storageWarnPct ?? WARN_RATIO * 100) / 100,
		crit: (m?.storageCriticalPct ?? CRIT_RATIO * 100) / 100,
	};
}
