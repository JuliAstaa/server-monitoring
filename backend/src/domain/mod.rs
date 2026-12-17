//! DTOs mirroring `frontend/src/lib/api/types.ts` (copied to `docs/contract/`).
//!
//! Rules from the contract: camelCase field names, enums spelled exactly as the TS unions,
//! sizes in bytes (`u64`), rates in bytes per second (`f64`), ratios 0..1 (`f64`), durations in
//! seconds, timestamps as ISO 8601 strings with milliseconds, chart time as epoch milliseconds.
//! Optional fields are omitted, never `null`.

pub mod activity;
pub mod common;
pub mod connection;
pub mod instance;
pub mod metrics;
pub mod network;
pub mod node;
pub mod serde_helpers;
pub mod settings;
pub mod storage;
pub mod summary;
pub mod task;
pub mod user;

pub use activity::*;
pub use common::*;
pub use connection::*;
pub use instance::*;
pub use metrics::*;
pub use network::*;
pub use node::*;
pub use settings::*;
pub use storage::*;
pub use summary::*;
pub use task::*;
pub use user::*;

#[cfg(test)]
mod contract_tests;
