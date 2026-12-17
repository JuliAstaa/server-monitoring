use std::{fmt, str::FromStr};

use serde::{Deserialize, Serialize};

use super::serde_helpers::bytes;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum InstanceType {
    Qemu,
    Lxc,
}

impl InstanceType {
    pub fn as_str(self) -> &'static str {
        match self {
            InstanceType::Qemu => "qemu",
            InstanceType::Lxc => "lxc",
        }
    }
}

impl FromStr for InstanceType {
    type Err = ();
    fn from_str(s: &str) -> Result<Self, ()> {
        match s {
            "qemu" => Ok(InstanceType::Qemu),
            "lxc" => Ok(InstanceType::Lxc),
            _ => Err(()),
        }
    }
}

impl fmt::Display for InstanceType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum InstanceStatus {
    Running,
    Stopped,
    Paused,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NodeStatus {
    Online,
    Offline,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum HealthLevel {
    Healthy,
    Warning,
    Critical,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TimeRange {
    #[serde(rename = "1h")]
    Hour,
    #[serde(rename = "6h")]
    SixHours,
    #[serde(rename = "24h")]
    Day,
    #[serde(rename = "7d")]
    Week,
}

impl TimeRange {
    /// Point count and spacing, matching the frontend charts:
    /// 1h = 60 x 1 min, 6h = 72 x 5 min, 24h = 96 x 15 min, 7d = 84 x 2 h.
    pub fn points_and_step_secs(self) -> (u32, u64) {
        match self {
            TimeRange::Hour => (60, 60),
            TimeRange::SixHours => (72, 300),
            TimeRange::Day => (96, 900),
            TimeRange::Week => (84, 7200),
        }
    }

    pub fn duration_secs(self) -> u64 {
        let (n, step) = self.points_and_step_secs();
        u64::from(n) * step
    }
}

/// Used/total pair in bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Usage {
    #[serde(with = "bytes")]
    pub used: u64,
    #[serde(with = "bytes")]
    pub total: u64,
}

impl Usage {
    /// 0..1; 0 when the total is unknown.
    pub fn ratio(&self) -> f64 {
        if self.total == 0 {
            0.0
        } else {
            self.used as f64 / self.total as f64
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct CpuUsage {
    /// 0..1
    pub usage: f64,
    pub cores: u32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_ranges_match_the_chart_spec() {
        assert_eq!(serde_json::to_string(&TimeRange::Week).unwrap(), r#""7d""#);
        assert_eq!(TimeRange::Hour.duration_secs(), 3600);
        assert_eq!(TimeRange::SixHours.duration_secs(), 6 * 3600);
        assert_eq!(TimeRange::Day.duration_secs(), 24 * 3600);
        assert_eq!(TimeRange::Week.duration_secs(), 7 * 24 * 3600);
    }

    #[test]
    fn usage_ratio_handles_unknown_totals() {
        assert_eq!(Usage { used: 5, total: 0 }.ratio(), 0.0);
        assert_eq!(Usage { used: 1, total: 4 }.ratio(), 0.25);
    }
}
