//! Port of `generateSeries` (`frontend/src/lib/api/mock/metrics.ts`): a daily rhythm, slow
//! drift, noise and rare spikes, deterministic per key and time bucket so charts stay stable
//! between refetches.

use chrono::{DateTime, Timelike, Utc};

use super::random::{Rng, hash};
use crate::domain::{MetricPoint, TimeRange};

#[derive(Debug, Clone, Copy, Default)]
pub struct Profile {
    pub cpu: Option<f64>,
    pub memory: Option<f64>,
    pub net_in: Option<f64>,
    pub net_out: Option<f64>,
    pub disk: Option<f64>,
    pub disk_io: Option<f64>,
    /// Epoch ms before which the series has no data (the guest was not running).
    pub active_since: Option<i64>,
}

fn clamp(v: f64, lo: f64, hi: f64) -> f64 {
    v.max(lo).min(hi)
}

pub fn generate(key: &str, range: TimeRange, p: &Profile, now_ms: i64) -> Vec<MetricPoint> {
    let (points, step_secs) = range.points_and_step_secs();
    let step = (step_secs * 1000) as i64;
    let end = now_ms.div_euclid(step) * step;
    let range_key = serde_json::to_value(range)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default();
    let seed = hash(&format!("{key}{range_key}"));
    let mut out = Vec::with_capacity(points as usize);
    for i in (0..points).rev() {
        let t = end - i64::from(i) * step;
        if p.active_since.is_some_and(|since| t < since) {
            continue;
        }
        let mut r = Rng::new(hash(&format!("{seed}:{}", t.div_euclid(step))));
        let at = DateTime::<Utc>::from_timestamp_millis(t).unwrap_or_default();
        let hour = f64::from(at.hour()) + f64::from(at.minute()) / 60.0;
        let daily = (((hour - 8.0) / 24.0) * std::f64::consts::TAU).sin();
        let drift = (t as f64 / 3.6e6 / 5.0 + f64::from(seed % 100)).sin();
        let spike = if r.float() > 0.985 {
            0.2 + r.float() * 0.2
        } else {
            0.0
        };
        let noise = (r.float() - 0.5) * 0.08;
        let mut m = MetricPoint {
            t,
            ..Default::default()
        };
        if let Some(cpu) = p.cpu {
            m.cpu = Some(clamp(
                cpu * (1.0 + 0.35 * daily + 0.15 * drift) + noise * 0.8 + spike * cpu * 1.8,
                0.005,
                0.99,
            ));
        }
        if let Some(mem) = p.memory {
            m.memory = Some(clamp(
                mem * (1.0 + 0.04 * daily + 0.03 * drift) + noise * 0.15,
                0.02,
                0.99,
            ));
        }
        if let Some(v) = p.net_in {
            m.net_in =
                Some((v * (1.0 + 0.55 * daily + 0.2 * drift + noise * 3.0 + spike * 2.5)).max(0.0));
        }
        if let Some(v) = p.net_out {
            m.net_out =
                Some((v * (1.0 + 0.5 * daily + 0.2 * drift + noise * 3.0 + spike * 1.5)).max(0.0));
        }
        if let Some(disk) = p.disk {
            let frac = f64::from(i) / f64::from(points);
            let growth = if range == TimeRange::Week {
                frac * 0.012
            } else {
                frac * 0.002
            };
            m.disk = Some(clamp(disk - growth + noise * 0.002, 0.0, 1.0));
        }
        if let Some(io) = p.disk_io {
            m.disk_read = Some((io * (1.0 + 0.4 * daily + noise * 4.0 + spike * 3.0)).max(0.0));
            m.disk_write =
                Some((io * 0.6 * (1.0 + 0.3 * daily + noise * 4.0 + spike * 4.0)).max(0.0));
        }
        out.push(m);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn point_counts_and_spacing_follow_the_range() {
        let p = Profile {
            cpu: Some(0.4),
            ..Default::default()
        };
        for (range, n, step) in [
            (TimeRange::Hour, 60, 60_000),
            (TimeRange::SixHours, 72, 300_000),
            (TimeRange::Day, 96, 900_000),
            (TimeRange::Week, 84, 7_200_000),
        ] {
            let s = generate("k", range, &p, 1_797_146_400_000);
            assert_eq!(s.len(), n);
            assert_eq!(s[1].t - s[0].t, step);
            assert!(
                s.iter()
                    .all(|m| (0.0..=1.0).contains(&m.cpu.unwrap()) && m.memory.is_none())
            );
        }
    }

    #[test]
    fn deterministic_per_key_and_bucket() {
        let p = Profile {
            net_in: Some(1e6),
            ..Default::default()
        };
        assert_eq!(
            generate("a", TimeRange::Hour, &p, 1_000_000_000),
            generate("a", TimeRange::Hour, &p, 1_000_000_000)
        );
    }

    #[test]
    fn nothing_before_active_since() {
        let now = 1_797_146_400_000;
        let p = Profile {
            cpu: Some(0.2),
            active_since: Some(now - 10 * 60_000),
            ..Default::default()
        };
        let s = generate("k", TimeRange::Hour, &p, now);
        assert_eq!(s.len(), 11);
    }
}
