import type { MetricPoint } from "#lib/api/types.js";

export type MetricKey = keyof Omit<MetricPoint, "t">;

export interface SeriesDef {
	key: MetricKey;
	label: string;
	/** CSS color token. Categorical order is fixed: chart-1 first, chart-2 second. */
	color: "var(--chart-1)" | "var(--chart-2)" | "var(--warning)";
}

/** Ratios (CPU, memory, disk usage) always use a fixed 0–100% axis. */
export const RATIO_TICKS = [0, 0.25, 0.5, 0.75, 1];

/** Even, human ticks for byte-based values (1024 units), so axes read 0 / 250 KB/s / 500 KB/s… */
export function byteTicks(data: MetricPoint[], series: SeriesDef[]): number[] | undefined {
	let max = 0;
	for (const p of data) for (const s of series) max = Math.max(max, Number(p[s.key] ?? 0));
	if (!(max > 0)) return undefined;
	const pow = Math.max(0, Math.floor(Math.log(max) / Math.log(1024)));
	const unit = 1024 ** pow;
	const scaled = max / unit;
	const raw = scaled / 3;
	const mag = 10 ** Math.floor(Math.log10(raw));
	const step = ([1, 2, 2.5, 5, 10].find((m) => m * mag >= raw) ?? 10) * mag;
	const ticks: number[] = [];
	for (let v = 0; v <= scaled + step * 0.001; v += step) ticks.push(v * unit);
	if (ticks[ticks.length - 1] < max) ticks.push(ticks.length * step * unit);
	return ticks;
}
