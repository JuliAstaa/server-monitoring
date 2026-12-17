//! In-memory sliding-window limiter for failed sign-ins, per client IP and per username.
//! A restart clears it, which is acceptable for a single-instance dashboard.

use std::{
    collections::{HashMap, VecDeque},
    sync::Mutex,
    time::{Duration, Instant},
};

pub struct FailureLimiter {
    window: Duration,
    max: usize,
    hits: Mutex<HashMap<String, VecDeque<Instant>>>,
}

impl FailureLimiter {
    pub fn new(max: usize, window: Duration) -> Self {
        Self {
            window,
            max,
            hits: Mutex::new(HashMap::new()),
        }
    }

    /// `Some(wait)` when `key` is over the limit.
    pub fn blocked(&self, key: &str, now: Instant) -> Option<Duration> {
        let mut map = self.hits.lock().ok()?;
        let q = map.get_mut(key)?;
        while q
            .front()
            .is_some_and(|t| now.duration_since(*t) >= self.window)
        {
            q.pop_front();
        }
        if q.is_empty() {
            map.remove(key);
            return None;
        }
        (q.len() >= self.max).then(|| self.window.saturating_sub(now.duration_since(q[0])))
    }

    pub fn fail(&self, key: &str, now: Instant) {
        if let Ok(mut map) = self.hits.lock() {
            // Bound memory under a spray of random usernames.
            if map.len() > 10_000 {
                let window = self.window;
                map.retain(|_, q| q.back().is_some_and(|t| now.duration_since(*t) < window));
            }
            let q = map.entry(key.to_owned()).or_default();
            q.push_back(now);
            while q.len() > self.max {
                q.pop_front();
            }
        }
    }

    pub fn clear(&self, key: &str) {
        if let Ok(mut map) = self.hits.lock() {
            map.remove(key);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_after_max_failures_until_the_window_passes() {
        let l = FailureLimiter::new(3, Duration::from_secs(60));
        let t0 = Instant::now();
        for i in 0..3 {
            assert!(l.blocked("ip:1", t0).is_none(), "attempt {i}");
            l.fail("ip:1", t0);
        }
        let wait = l.blocked("ip:1", t0 + Duration::from_secs(10)).unwrap();
        assert_eq!(wait, Duration::from_secs(50));
        assert!(l.blocked("ip:2", t0).is_none(), "keys are independent");
        assert!(l.blocked("ip:1", t0 + Duration::from_secs(61)).is_none());
        l.fail("u:a", t0);
        l.clear("u:a");
        assert!(l.blocked("u:a", t0).is_none());
    }
}
