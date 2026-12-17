//! The time grid of each range and the merge of per-field series into `MetricPoint`s.

use std::collections::BTreeMap;

use crate::domain::{MetricPoint, TimeRange};

/// Seconds since the epoch. `end` is aligned to `step`, so repeated queries hit the cache.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Window {
    pub start: i64,
    pub end: i64,
    pub step: i64,
}

pub fn window(range: TimeRange, now_secs: i64) -> Window {
    let (points, step) = range.points_and_step_secs();
    let step = step as i64;
    let end = now_secs - now_secs.rem_euclid(step);
    Window {
        start: end - (i64::from(points) - 1) * step,
        end,
        step,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Cpu,
    Memory,
    NetIn,
    NetOut,
    Disk,
    DiskRead,
    DiskWrite,
}

impl Field {
    fn is_ratio(self) -> bool {
        matches!(self, Field::Cpu | Field::Memory | Field::Disk)
    }

    fn set(self, p: &mut MetricPoint, v: f64) {
        let slot = match self {
            Field::Cpu => &mut p.cpu,
            Field::Memory => &mut p.memory,
            Field::NetIn => &mut p.net_in,
            Field::NetOut => &mut p.net_out,
            Field::Disk => &mut p.disk,
            Field::DiskRead => &mut p.disk_read,
            Field::DiskWrite => &mut p.disk_write,
        };
        *slot = Some(v);
    }
}

/// One `(epoch ms, value)` list per field → points sorted by `t`. NaN/∞ are dropped,
/// ratios clamped to 0..1, negative rates (counter resets) to 0.
pub fn merge(series: Vec<(Field, Vec<(i64, f64)>)>) -> Vec<MetricPoint> {
    let mut by_t: BTreeMap<i64, MetricPoint> = BTreeMap::new();
    for (field, values) in series {
        for (t, v) in values {
            if !v.is_finite() {
                continue;
            }
            let v = if field.is_ratio() {
                v.clamp(0.0, 1.0)
            } else {
                v.max(0.0)
            };
            field.set(
                by_t.entry(t).or_insert_with(|| MetricPoint {
                    t,
                    ..Default::default()
                }),
                v,
            );
        }
    }
    by_t.into_values().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_match_the_range_table() {
        let now = 1_797_146_437; // not aligned
        for (range, n, step) in [
            (TimeRange::Hour, 60, 60),
            (TimeRange::SixHours, 72, 300),
            (TimeRange::Day, 96, 900),
            (TimeRange::Week, 84, 7200),
        ] {
            let w = window(range, now);
            assert_eq!(w.step, step);
            assert_eq!(w.end % step, 0);
            assert!(w.end <= now && now - w.end < step);
            assert_eq!((w.end - w.start) / step + 1, n);
        }
    }

    #[test]
    fn merge_sorts_clamps_and_drops() {
        let pts = merge(vec![
            (Field::Cpu, vec![(2000, 1.7), (1000, 0.5), (3000, f64::NAN)]),
            (Field::NetIn, vec![(1000, -5.0), (3000, 42.0)]),
        ]);
        assert_eq!(pts.len(), 3);
        assert_eq!(
            (pts[0].t, pts[0].cpu, pts[0].net_in),
            (1000, Some(0.5), Some(0.0))
        );
        assert_eq!((pts[1].cpu, pts[1].net_in), (Some(1.0), None));
        assert_eq!((pts[2].cpu, pts[2].net_in), (None, Some(42.0)));
    }
}
