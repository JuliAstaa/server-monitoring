//! Ports of the frontend mock's helpers (`frontend/src/lib/api/mock/data.ts`), bit for bit,
//! so the demo cluster looks the same from both sides.

/// FNV-1a over UTF-16 code units (JavaScript `charCodeAt`).
pub fn hash(s: &str) -> u32 {
    let mut h: u32 = 2_166_136_261;
    for c in s.encode_utf16() {
        h ^= u32::from(c);
        h = h.wrapping_mul(16_777_619);
    }
    h
}

/// mulberry32: small, fast, deterministic.
pub struct Rng(u32);

impl Rng {
    pub fn new(seed: u32) -> Self {
        Rng(if seed == 0 { 1 } else { seed })
    }

    /// Uniform in `[0, 1)`.
    pub fn float(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x6d2b_79f5);
        let a = self.0;
        let mut t = (a ^ (a >> 15)).wrapping_mul(1 | a);
        t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t;
        f64::from(t ^ (t >> 14)) / 4_294_967_296.0
    }

    pub fn below(&mut self, n: usize) -> usize {
        ((self.float() * n as f64) as usize).min(n.saturating_sub(1))
    }
}

/// Live values wobble a little every 5 seconds, like the mock.
pub fn jitter(key: &str, v: f64, spread: f64, now_ms: i64) -> f64 {
    let mut r = Rng::new(hash(key) ^ ((now_ms / 5000) as u32));
    (v * (1.0 + (r.float() - 0.5) * spread * 2.0)).max(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Reference values computed with the frontend's JavaScript implementation.
    #[test]
    fn matches_the_javascript_implementation() {
        assert_eq!(hash(""), 2_166_136_261);
        // node -e 'h=2166136261;for(c of "a"){h^=c.charCodeAt(0);h=Math.imul(h,16777619)}console.log(h>>>0)'
        assert_eq!(hash("a"), 3_826_002_220);
        assert_eq!(hash("opnsense-fw"), 4_065_854_514);
        let mut r = Rng::new(424_242);
        for expected in [0.1287079993635416, 0.23631658218801022, 0.18376533640548587] {
            assert_eq!(r.float(), expected);
        }
    }
}
