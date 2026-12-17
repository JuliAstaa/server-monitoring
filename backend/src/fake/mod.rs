//! The demo cluster (`PROXMOX_FAKE=true`): the same `calm-lab` data as the frontend mock,
//! served through the real API so frontend and backend can be developed without Proxmox.

pub mod cluster;
pub mod demo;
pub mod metrics;
pub mod random;
pub mod seed;
pub mod series;

pub use cluster::FakeCluster;
pub use metrics::FakeMetrics;
