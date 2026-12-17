import type { MetricPoint, TimeRange } from "../types";
import { hash, rng } from "./data";

const RANGE: Record<TimeRange, { points: number; stepMs: number }> = {
  "1h": { points: 60, stepMs: 60_000 },
  "6h": { points: 72, stepMs: 5 * 60_000 },
  "24h": { points: 96, stepMs: 15 * 60_000 },
  "7d": { points: 84, stepMs: 2 * 3600_000 },
};

export interface SeriesProfile {
  cpu?: number; // typical 0..1
  memory?: number;
  netIn?: number; // bytes/s
  netOut?: number;
  disk?: number;
  diskIo?: number; // bytes/s
  /** Epoch ms before which the series has no data (instance was stopped). */
  activeSince?: number | null;
}

const clamp = (v: number, lo = 0, hi = 1) => Math.min(hi, Math.max(lo, v));

/**
 * Realistic-looking time series: a daily rhythm, slow drift, noise, and occasional spikes.
 * Deterministic per key + bucket so charts do not reshuffle on every refetch.
 */
export function generateSeries(key: string, range: TimeRange, profile: SeriesProfile, now = Date.now()): MetricPoint[] {
  const { points, stepMs } = RANGE[range];
  const end = Math.floor(now / stepMs) * stepMs;
  const out: MetricPoint[] = [];
  const seed = hash(key + range);
  for (let i = points - 1; i >= 0; i--) {
    const t = end - i * stepMs;
    if (profile.activeSince != null && t < profile.activeSince) continue;
    const r = rng(hash(`${seed}:${Math.floor(t / stepMs)}`));
    const hour = new Date(t).getHours() + new Date(t).getMinutes() / 60;
    const daily = Math.sin(((hour - 8) / 24) * Math.PI * 2); // peak mid-afternoon
    const drift = Math.sin(t / 3.6e6 / 5 + (seed % 100));
    const spike = r() > 0.985 ? 0.2 + r() * 0.2 : 0;
    const noise = (r() - 0.5) * 0.08;
    const p: MetricPoint = { t };
    if (profile.cpu !== undefined) p.cpu = clamp(profile.cpu * (1 + 0.35 * daily + 0.15 * drift) + noise * 0.8 + spike * profile.cpu * 1.8, 0.005, 0.99);
    if (profile.memory !== undefined) p.memory = clamp(profile.memory * (1 + 0.04 * daily + 0.03 * drift) + noise * 0.15, 0.02, 0.99);
    if (profile.netIn !== undefined) p.netIn = Math.max(0, profile.netIn * (1 + 0.55 * daily + 0.2 * drift + noise * 3 + spike * 2.5));
    if (profile.netOut !== undefined) p.netOut = Math.max(0, profile.netOut * (1 + 0.5 * daily + 0.2 * drift + noise * 3 + spike * 1.5));
    if (profile.disk !== undefined) {
      const growth = range === "7d" ? (i / points) * 0.012 : (i / points) * 0.002;
      p.disk = clamp(profile.disk - growth + noise * 0.002);
    }
    if (profile.diskIo !== undefined) {
      p.diskRead = Math.max(0, profile.diskIo * (1 + 0.4 * daily + noise * 4 + spike * 3));
      p.diskWrite = Math.max(0, profile.diskIo * 0.6 * (1 + 0.3 * daily + noise * 4 + spike * 4));
    }
    out.push(p);
  }
  return out;
}
