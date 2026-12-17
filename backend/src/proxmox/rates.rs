//! Bytes-per-second from Proxmox's cumulative counters (`netin`/`netout` since guest start).

use std::collections::HashMap;

#[derive(Debug, Default)]
pub struct RateTracker {
    prev: HashMap<String, (f64, f64, f64)>,
}

impl RateTracker {
    /// `at` is seconds on a monotonic clock. Returns `(in, out)` in bytes/s: 0 on the first
    /// sample and after a counter reset (guest restarted). Keys not seen in this round are
    /// forgotten by [`RateTracker::retain`].
    pub fn update(&mut self, key: &str, rx: f64, tx: f64, at: f64) -> (f64, f64) {
        let rate = match self.prev.get(key) {
            Some(&(prx, ptx, pat)) if at > pat => {
                let dt = at - pat;
                let r = |now: f64, before: f64| {
                    if now >= before {
                        (now - before) / dt
                    } else {
                        0.0
                    }
                };
                (r(rx, prx), r(tx, ptx))
            }
            _ => (0.0, 0.0),
        };
        self.prev.insert(key.to_owned(), (rx, tx, at));
        rate
    }

    pub fn retain(&mut self, keep: impl Fn(&str) -> bool) {
        self.prev.retain(|k, _| keep(k));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_sample_delta_and_reset() {
        let mut t = RateTracker::default();
        assert_eq!(
            t.update("qemu/100", 1000.0, 500.0, 0.0),
            (0.0, 0.0),
            "no rate yet"
        );
        assert_eq!(
            t.update("qemu/100", 21_000.0, 2500.0, 10.0),
            (2000.0, 200.0)
        );
        assert_eq!(
            t.update("qemu/100", 300.0, 100.0, 20.0),
            (0.0, 0.0),
            "counter reset after restart"
        );
        assert_eq!(t.update("qemu/100", 1300.0, 600.0, 30.0), (100.0, 50.0));
        assert_eq!(
            t.update("qemu/100", 1300.0, 600.0, 30.0),
            (0.0, 0.0),
            "same instant"
        );
        t.retain(|k| k != "qemu/100");
        assert_eq!(
            t.update("qemu/100", 9999.0, 9999.0, 40.0),
            (0.0, 0.0),
            "forgotten guests start over"
        );
    }
}
